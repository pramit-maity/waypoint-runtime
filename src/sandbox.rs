//! Only the parent reads user paths, owns the network policy and writes snapshots.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    env,
    io::{Read, Write},
    process::{Command, Stdio},
    rc::Rc,
};
use url::Url;
use waypoint_runtime::{
    Resource, Run, Runtime,
    network::{Network, Reply, Request},
};
const MAX_FRAME: usize = 40 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
pub struct Input {
    pub addr: String,
    pub html: String,
    pub resources: Vec<(String, String, String)>,
    pub network: bool,
    pub policies: Vec<String>,
    pub visible: String,
    pub run: bool,
    pub code: Option<String>,
    pub clicks: Vec<String>,
    pub ms: u64,
    pub snapshot: bool,
    pub check: bool,
}
#[derive(Serialize, Deserialize)]
pub struct Output {
    pub title: String,
    pub value: Option<String>,
    pub report: serde_json::Value,
    pub html: Option<String>,
    pub policy: String,
    pub passed: bool,
}
#[derive(Serialize, Deserialize)]
enum Frame {
    Socket(u32, waypoint_runtime::socket::Command),
    Fetch(String, Request),
    Done(Result<Output, String>),
}
fn write(w: &mut impl Write, item: &impl Serialize) -> Result<(), String> {
    let bytes = serde_json::to_vec(item).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_FRAME {
        return Err("IPC output limit".into());
    }
    w.write_all(&(bytes.len() as u32).to_le_bytes())
        .and_then(|_| w.write_all(&bytes))
        .and_then(|_| w.flush())
        .map_err(|e| e.to_string())
}
fn read<T: DeserializeOwned>(r: &mut impl Read) -> Result<T, String> {
    let mut size = [0; 4];
    r.read_exact(&mut size)
        .map_err(|e| format!("Renderer communication failed ({e})"))?;
    let n = u32::from_le_bytes(size) as usize;
    if n > MAX_FRAME {
        return Err("IPC input limit".into());
    }
    let mut bytes = vec![0; n];
    r.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}
pub fn run(input: Input, net: Network) -> Result<Output, String> {
    session(input, net, false)
}

/// The desktop never passes a page address as a CLI option or a file name.
pub fn desktop() -> Result<bool, String> {
    type DesktopInput = (String, String, Vec<(String, String)>, Vec<String>, String);
    let (addr, html, scripts, policies, visible): DesktopInput =
        read(&mut std::io::stdin().lock())?;
    let url = Url::parse(&addr).map_err(|e| e.to_string())?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || html.len() > 5 * 1024 * 1024
    {
        return Err("invalid document".into());
    }
    if visible.len() > 16384
        || policies.len() > 32
        || policies.iter().map(String::len).sum::<usize>() > 65536
        || scripts.len() > 12
        || scripts.iter().any(|(u, body)| {
            body.len() > 2 << 20 || Url::parse(u).map_or(true, |s| s.origin() != url.origin())
        })
    {
        return Err("Invalid preload".into());
    }
    let resources = scripts
        .into_iter()
        .map(|(u, body)| (u, "text/javascript".into(), body))
        .collect();
    let net = Network::new(url);
    session(
        Input {
            addr,
            html,
            resources,
            network: policies.is_empty(),
            policies,
            visible,
            run: true,
            code: None,
            clicks: vec![],
            ms: 180,
            snapshot: true,
            check: false,
        },
        net,
        true,
    )?;
    Ok(true)
}
fn session(input: Input, net: Network, live: bool) -> Result<Output, String> {
    let mut cmd = Command::new(env::current_exe().map_err(|e| e.to_string())?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.arg(if live { "--live" } else { "--renderer" })
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    if let Some(w) = env::var_os("SystemRoot") {
        cmd.env("SystemRoot", w);
    }
    let sockets =
        waypoint_runtime::socket::Sockets::new(Url::parse(&input.addr).map_err(|e| e.to_string())?);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let result = (|| {
        let mut sink = child.stdin.take().ok_or("No child input")?;
        let mut source = child.stdout.take().ok_or("No child output")?;
        write(&mut sink, &input)?;
        for _ in 0..=512 {
            match read(&mut source)? {
                Frame::Socket(id, cmd) => {
                    if !input.network {
                        return Err("Socket requested in offline mode".into());
                    }
                    write(&mut sink, &sockets.call(id, cmd))?;
                }
                Frame::Fetch(url, req) => {
                    if !input.network {
                        return Err("Offline renderer requested network".into());
                    }
                    let reply = Url::parse(&url)
                        .map_err(|e| e.to_string())
                        .and_then(|url| net.exchange(&url, req));
                    write(&mut sink, &reply)?;
                }
                Frame::Done(result) if live => {
                    let out = result?;
                    write(
                        &mut std::io::stdout().lock(),
                        &(
                            &out.html,
                            &out.report["errors"],
                            &out.report["remaining"],
                            &out.report["changes"],
                        ),
                    )?;
                    let Ok(event) = read::<Option<String>>(&mut std::io::stdin().lock()) else {
                        write(&mut sink, &Some("\0"))?;
                        return Ok(out);
                    };
                    if event.as_ref().is_some_and(|s| s.len() > 512) {
                        return Err("action too long".into());
                    }
                    write(&mut sink, &event)?;
                }
                Frame::Done(result) => return result,
            }
        }
        Err("IPC request budget exceeded".into())
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let out = result?;
    if !status.success() {
        return Err(format!("Renderer failure {status}"));
    }
    Ok(out)
}
fn exchange(url: &Url, req: Request) -> Result<Reply, String> {
    write(
        &mut std::io::stdout().lock(),
        &Frame::Fetch(url.to_string(), req),
    )?;
    read::<Result<Reply, String>>(&mut std::io::stdin().lock())?
}
pub fn renderer() -> Result<bool, String> {
    let result = render();
    if env::args().nth(1).as_deref() == Some("--live") && result.is_ok() {
        return Ok(true);
    }
    write(&mut std::io::stdout().lock(), &Frame::Done(result))?;
    Ok(true)
}
fn render() -> Result<Output, String> {
    let policy =
        super::platform::restrict().map_err(|e| format!("Could not establish sandbox ({e})"))?;
    let input: Input = read(&mut std::io::stdin().lock())?;
    if input.check {
        #[cfg(target_os = "linux")]
        {
            if std::fs::File::open("/dev/null").is_ok()
                || std::net::UdpSocket::bind("127.0.0.1:0").is_ok()
            {
                return Err("OS restrictions ineffective".into());
            }
        }
    }
    let mut rt = Runtime::new(&input.addr, &input.html)?;
    rt.seed_cookies(&input.visible);
    if !input.policies.is_empty() {
        rt.restrict_scripts(&input.policies);
    } else if input.network {
        rt.set_transport(Some(Rc::new(exchange)));
        rt.set_socket_transport(Some(Rc::new(|id, cmd| {
            write(&mut std::io::stdout().lock(), &Frame::Socket(id, cmd))?;
            read::<Result<waypoint_runtime::socket::ResultFrame, String>>(
                &mut std::io::stdin().lock(),
            )?
        })))
    } else {
        rt.set_network_enabled(false)
    }
    for (path, mime, text) in input.resources {
        if matches!(mime.as_str(), "text/javascript" | "application/json") {
            rt.register_module(&path, &text)?;
        }
        rt.register_resource(&path, Resource::new(&mime, text))?;
    }
    let mut report = if input.run {
        rt.start()
    } else {
        Run::default()
    };
    let mut value = None;
    if let Some(code) = input.code {
        let r = rt.eval(&code);
        if r.kind != "undefined" {
            value = Some(r.value.clone())
        }
        report.merge(r)
    }
    for selector in input.clicks {
        report.merge(rt.click(&selector))
    }
    let tasks = rt.advance(input.ms, 4096);
    report.clock_ms = tasks.clock_ms;
    report.tasks = tasks.tasks;
    report.remaining = tasks.remaining;
    report.console.extend(tasks.console);
    report.errors.extend(tasks.errors);
    report.dropped_messages += tasks.dropped_messages;
    if env::args().nth(1).as_deref() == Some("--live") {
        let mut previous = String::new();
        for _ in 0..=512 {
            let html = rt.html();
            if html.len() > 5 * 1024 * 1024 {
                return Err("page snapshot limit".into());
            }
            let out = Output {
                title: rt.title(),
                value: None,
                passed: report.passed(),
                report: serde_json::json!({"changes":rt.take_document_changes(),"errors":report.errors.iter().take(16).map(|s|s.chars().take(240).collect::<String>()).collect::<Vec<_>>(),"remaining":report.remaining}),
                html: (previous != html).then(|| html.clone()),
                policy: policy.into(),
            };
            previous = html;
            write(&mut std::io::stdout().lock(), &Frame::Done(Ok(out)))?;
            let event: Option<String> = read(&mut std::io::stdin().lock())?;
            if event.as_deref() == Some("\0") {
                return Ok(Output {
                    title: String::new(),
                    value: None,
                    report: serde_json::Value::Null,
                    html: None,
                    passed: true,
                    policy: policy.into(),
                });
            }
            let click = event.map(|s| rt.click(&s));
            report = rt.advance(250, 256);
            if let Some(r) = click {
                report.merge(r)
            }
        }
    }
    Ok(Output {
        title: rt.title(),
        value,
        passed: report.passed(),
        report: serde_json::to_value(report).map_err(|e| e.to_string())?,
        html: input.snapshot.then(|| rt.html()),
        policy: policy.into(),
    })
}
