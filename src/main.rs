#![deny(unsafe_code)]
#[allow(unsafe_code)]
mod platform;
mod sandbox;
mod verify;
use serde_json::json;
use std::{
    env,
    fs::OpenOptions,
    io::Write,
    path::Path,
    process::{self, ExitCode},
    sync::mpsc,
    thread,
    time::Duration,
};
use url::Url;
use waypoint_runtime::{Resource, Runtime, network::Network};
const HELP: &str = r##"Waypoint Runtime 0.7.0 | Component 11

waypoint-runtime --open https://example.org/  Download a page and run its scripts
waypoint-runtime --sandbox-test            Verify renderer policy setup
waypoint-runtime --demo                    Run a page and click its button
waypoint-runtime --self-test               Run offline integration checks
waypoint-runtime --compare                 Run the original 132 checks
waypoint-runtime --check-v3                Run shadow, network and worker checks
waypoint-runtime --verify                  Run extended tests on local loopback
waypoint-runtime --eval "document.title"   Evaluate trusted JavaScript
waypoint-runtime file.html                 Parse only, without page scripts
    --run-scripts                          Execute the page's scripts
    --url https://host.example/app/        Set the page address
    --resource /items.json=items.json      Register a local text response
    --click "#go"                          Click the first matching element
    --advance-ms 1000                      Run tasks up to this virtual time
    --offline                              Disable all live requests
    --no-scripts                           Disable automatic scripts for --open
    --out snapshot.html                    Create a new HTML snapshot
    --json                                 Print structured results

Network access defaults to on. Local scripts require --run-scripts. Experimental sandbox."##;
const BASE: &str = "https://waypoint.invalid/page/";
fn compare() -> Result<bool, String> {
    let tests: Vec<(String, String, String)> =
        serde_json::from_str(include_str!("../tests/cases.json")).map_err(|e| e.to_string())?;
    if tests.is_empty() {
        return Err("No tests".into());
    }
    let mut cases = vec![];
    let mut passed = 0;
    for (area, name, expression) in &tests {
        let mut rt = Runtime::new(BASE, include_str!("../tests/fixture.html"))?;
        let start = rt.start();
        if !start.passed() {
            return Err(start.errors.join("\n"));
        }
        let r = rt.eval(expression);
        let ok = r.passed() && r.value == "true" && r.kind == "boolean";
        passed += usize::from(ok);
        cases.push(json!({"area":area,"name":name,"pass":ok,"value":r.value,"errors":r.errors}));
    }
    println!(
        "{}",
        json!({"engine":"Waypoint Runtime","passed":passed,"total":tests.len(),"cases":cases})
    );
    Ok(passed == tests.len())
}
fn self_test() -> Result<bool, String> {
    let mut rt = Runtime::new(BASE, include_str!("../examples/demo.html"))?;
    let start = rt.start();
    let click = rt.click("#run");
    let pump = rt.advance(100, 8);
    let count = rt.eval("document.querySelector('output').textContent");
    if !start.passed()
        || !click.passed()
        || !pump.passed()
        || !count.passed()
        || count.value != "3 / 3"
        || rt.title() != "Waypoint · Complete"
        || pump.remaining != 0
    {
        return Err(format!(
            "DOM test failed {start:?} {click:?} {pump:?} {count:?}"
        ));
    }
    let mut rt = Runtime::new(BASE, include_str!("../examples/data.html"))?;
    rt.register_resource(
        "/items.json",
        Resource::new("application/json", include_str!("../examples/items.json")),
    )?;
    let start = rt.start();
    let click = rt.click("#load");
    let pump = rt.advance(100, 4);
    if !start.passed()
        || !click.passed()
        || !pump.passed()
        || !rt.html().contains("<output>₹42.00</output>")
    {
        return Err(format!("Fetch test failed {start:?} {click:?} {pump:?}"));
    }
    println!("PASS DOM, click, observer, promises, timers, frame, fetch and JSON");
    Ok(true)
}
fn safe(s: &str) -> String {
    s.chars()
        .map(|ch| {
            if ch.is_control() && !matches!(ch, '\n' | '\t') {
                '�'
            } else {
                ch
            }
        })
        .collect()
}
fn cli() -> Result<bool, String> {
    let mut args = env::args().skip(1).peekable();
    let mut demo = args.peek().is_none();
    let (mut file, mut code, mut out) = (None, None, None);
    let (mut run, mut json_out) = (false, false);
    let mut addr = BASE.to_owned();
    let mut network = true;
    let mut open = None;
    let mut no_scripts = false;
    let mut check = false;
    let mut legacy = false;
    let mut explicit = false;
    let mut ms = 100u64;
    let (mut resources, mut clicks) = (vec![], vec![]);
    while let Some(key) = args.next() {
        let mut next = || {
            args.next()
                .ok_or_else(|| format!("Missing value for {key}"))
        };
        match key.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(true);
            }
            "--version" => {
                println!("Waypoint Runtime {}", env!("CARGO_PKG_VERSION"));
                return Ok(true);
            }
            "--compare" => return compare(),
            "--verify" => return verify::run(),
            "--check-v3" => return verify::features(),
            "--self-test" => return self_test(),
            "--demo" => demo = true,
            "--run-scripts" => run = true,
            "--json" => json_out = true,
            "--click" => clicks.push(next()?),
            "--url" => {
                addr = next()?;
                explicit = true
            }
            "--allow-network" => legacy = true,
            "--open" => open = Some(next()?),
            "--no-scripts" => no_scripts = true,
            "--offline" => network = false,
            "--sandbox-test" => check = true,
            "--resource" => resources.push(next()?),
            "--out" if out.is_none() => out = Some(next()?),
            "--eval" | "-e" if code.is_none() => code = Some(next()?),
            "--advance-ms" => {
                ms = next()?
                    .parse::<u64>()
                    .ok()
                    .filter(|&n| n <= 86_400_000)
                    .ok_or("Invalid virtual time")?
            }
            _ if file.is_none() && !key.starts_with('-') => file = Some(key),
            _ => return Err(format!("Unknown or conflicting argument {key}")),
        }
    }
    if demo && file.is_some() {
        return Err("Choose --demo or a local file".into());
    }
    if legacy && !explicit && open.is_none() {
        return Err(
            "The legacy --allow-network switch requires --url. Networking now defaults to on."
                .into(),
        );
    }
    if open.is_some() && (demo || file.is_some() || explicit || !network) {
        return Err("--open requires networking and a single URL".into());
    }
    if let Some(url) = &open {
        addr = url.clone()
    }
    let base = Url::parse(&addr).map_err(|e| e.to_string())?;
    let mut net = Network::new(base);
    let html = if open.is_some() {
        let response = net.open()?;
        addr = response.url;
        run = !no_scripts;
        let content = response
            .headers
            .get("content-type")
            .map(String::as_str)
            .unwrap_or("");
        let label = content.split(';').skip(1).find_map(|s| {
            let (k, v) = s.trim().split_once('=')?;
            if k.eq_ignore_ascii_case("charset") {
                encoding_rs::Encoding::for_label(v.trim_matches('"').as_bytes())
            } else {
                None
            }
        });
        let text = label
            .unwrap_or(encoding_rs::UTF_8)
            .decode(&response.body)
            .0
            .into_owned();
        if !content
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .eq_ignore_ascii_case("text/html")
        {
            run = false;
            format!(
                "<pre>{}</pre>",
                text.replace('&', "&amp;").replace('<', "&lt;")
            )
        } else {
            text
        }
    } else if demo {
        run = true;
        clicks.insert(0, "#run".into());
        include_str!("../examples/demo.html").to_owned()
    } else if let Some(path) = file {
        waypoint_js::read_source(Path::new(&path))?
    } else {
        "<!doctype html><title>Waypoint</title><body></body>".into()
    };
    let mut supplied = vec![];
    for spec in resources {
        let (path, file) = spec.split_once('=').ok_or("Expected /path=filename")?;
        let text = waypoint_js::read_source(Path::new(file))?;
        let mime = match Path::new(file).extension().and_then(|v| v.to_str()) {
            Some("js" | "mjs") => "text/javascript",
            Some("json") => "application/json",
            Some("html") => "text/html",
            _ => "text/plain",
        };
        supplied.push((path.to_owned(), mime.to_owned(), text));
    }
    let output = sandbox::run(
        sandbox::Input {
            addr,
            html,
            resources: supplied,
            network,
            policies: vec![],
            visible: String::new(),
            run: run && !no_scripts,
            code,
            clicks,
            ms,
            snapshot: out.is_some(),
            check,
        },
        net,
    )?;
    let report = &output.report;
    if let Some(path) = out {
        let mut f = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|e| format!("{path} • {e}"))?;
        f.write_all(output.html.as_deref().ok_or("Snapshot missing")?.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    if json_out {
        println!(
            "{}",
            json!({"title":output.title,"report":report,"value":output.value,"sandbox":output.policy,"network":network})
        )
    } else {
        if check {
            println!("PASS renderer sandbox {}", safe(&output.policy))
        }
        for m in report["console"].as_array().ok_or("Invalid report")? {
            println!(
                "[{}] {}",
                safe(m["level"].as_str().unwrap_or("")),
                safe(m["text"].as_str().unwrap_or(""))
            )
        }
        for e in report["errors"].as_array().ok_or("Invalid report")? {
            eprintln!("{}", safe(e.as_str().unwrap_or("")))
        }
        if let Some(v) = output.value {
            println!("{}", safe(&v))
        }
        println!(
            "{}  |  {} ms  |  {} tasks run  |  {} pending",
            safe(&output.title),
            report["clock_ms"],
            report["tasks"],
            report["remaining"]
        );
    }
    Ok(output.passed)
}
fn main() -> ExitCode {
    let mode = env::args().nth(1);
    if matches!(mode.as_deref(), Some("--desktop" | "--live")) {
        let task = thread::Builder::new()
            .stack_size(32 * 1024 * 1024)
            .spawn(move || {
                if mode.as_deref() == Some("--desktop") {
                    sandbox::desktop()
                } else {
                    sandbox::renderer()
                }
            });
        return match task.map(|t| t.join()) {
            Ok(Ok(Ok(true))) => ExitCode::SUCCESS,
            Ok(Ok(Err(e))) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
            _ => ExitCode::FAILURE,
        };
    }
    let (tx, rx) = mpsc::channel();
    let worker = thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let _ = tx.send(if env::args().nth(1).as_deref() == Some("--renderer") {
                sandbox::renderer()
            } else {
                cli()
            });
        });
    if worker.is_err() {
        return ExitCode::FAILURE;
    }
    match rx.recv_timeout(Duration::from_secs(30)) {
        Ok(Ok(true)) => ExitCode::SUCCESS,
        Ok(Ok(false)) => ExitCode::FAILURE,
        Ok(Err(e)) => {
            eprintln!("{}", safe(&e));
            ExitCode::FAILURE
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            eprintln!("Execution deadline reached");
            process::exit(124)
        }
        Err(_) => {
            eprintln!("Runtime worker stopped unexpectedly");
            ExitCode::FAILURE
        }
    }
}
