//! End-to-end tests use only ephemeral loopback listeners.
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use waypoint_runtime::Runtime;
const CLI: &str = env!("CARGO_BIN_EXE_waypoint-runtime");
struct Fixture {
    base: String,
    log: Arc<Mutex<Vec<String>>>,
    done: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Fixture {
    fn new() -> Self {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        l.set_nonblocking(true).unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let log = Arc::new(Mutex::new(vec![]));
        let done = Arc::new(AtomicBool::new(false));
        let (stop, records) = (done.clone(), log.clone());
        let worker = thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                match l.accept() {
                    Ok((s, _)) => {
                        let _ = serve(s, &records);
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2))
                    }
                    Err(e) => panic!("{e}"),
                }
            }
        });
        Self {
            base,
            done,
            log,
            worker: Some(worker),
        }
    }
    fn page(&self) -> String {
        format!("{}/page", self.base)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        self.worker.take().unwrap().join().unwrap()
    }
}
fn serve(mut s: TcpStream, log: &Mutex<Vec<String>>) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(4)))?;
    let mut r = BufReader::new(&s);
    let mut head = String::new();
    loop {
        let mut row = String::new();
        if r.read_line(&mut row)? == 0 || row.trim().is_empty() {
            break;
        }
        head.push_str(&row)
    }
    let mut words = head.split_ascii_whitespace();
    let verb = words.next().unwrap();
    let path = words.next().unwrap();
    let header = |k: &str| {
        head.lines()
            .find_map(|l| {
                l.split_once(':')
                    .filter(|(key, _)| key.eq_ignore_ascii_case(k))
                    .map(|(_, v)| v.trim())
            })
            .unwrap_or("")
    };
    log.lock().unwrap().push(head.clone());
    let mut body = vec![0; header("content-length").parse().unwrap_or(0)];
    r.read_exact(&mut body)?;
    let mut code = 200;
    let mut headers = String::new();
    let mut mime = "text/plain";
    let result = match path {
        "/page" => {
            mime = "text/html; charset=utf-8";
            br#"<!doctype html><title>page</title><script src="/main.js"></script><script type="module" src="/module.js"></script>"#.to_vec()
        }
        "/main.js" => {
            mime = "application/javascript";
            b"globalThis.seed=40;fetch('/gzip').then(r=>r.text()).then(v=>console.log(v))".to_vec()
        }
        "/module.js" => {
            mime = "text/javascript";
            b"import {add} from './child.js'; document.title='result '+add(seed)".to_vec()
        }
        "/child.js" => {
            mime = "text/javascript";
            b"export function add(n){return n+2}".to_vec()
        }
        "/gzip" => {
            headers = "Content-Encoding: gzip\r\n".into();
            let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(b"decoded")?;
            enc.finish()?
        }
        "/cors" => {
            headers = format!(
                "Access-Control-Allow-Origin: {}\r\nAccess-Control-Allow-Methods: PUT\r\nAccess-Control-Allow-Headers: x-waypoint\r\nAccess-Control-Expose-Headers: x-visible\r\nX-Visible: yes\r\nX-Private: no\r\n",
                header("origin")
            );
            if verb == "OPTIONS" { vec![] } else { body }
        }
        "/wild" => {
            headers = "Access-Control-Allow-Origin: *\r\n".into();
            b"wild".to_vec()
        }
        "/private" => b"private".to_vec(),
        "/worker.js" => {
            mime = "text/javascript";
            br#"self.addEventListener('install',e=>e.waitUntil(caches.open('test').then(c=>c.add('/gzip'))));self.addEventListener('activate',e=>e.waitUntil(clients.claim()));self.addEventListener('fetch',e=>{if(e.request.url.endsWith('/cached'))e.respondWith(caches.match('/gzip'));if(e.request.url.endsWith('/probe'))e.respondWith(new Response(typeof document+','+typeof window))})"#.to_vec()
        }
        "/fail.js" => {
            mime = "text/javascript";
            b"oninstall=e=>e.waitUntil(Promise.reject(Error('no')))".to_vec()
        }
        "/bad" => {
            code = 302;
            headers = "Location: file:///forbidden\r\n".into();
            vec![]
        }
        _ => {
            code = 404;
            vec![]
        }
    };
    write!(
        s,
        "HTTP/1.1 {code} OK\r\nContent-Length: {}\r\nContent-Type: {mime}\r\n{headers}Connection: close\r\n\r\n",
        result.len()
    )?;
    s.write_all(&result)
}
fn cli(a: &[&str]) -> Value {
    let out = Command::new(CLI).args(a).output().unwrap();
    assert!(
        out.status.success(),
        "{a:?}: {} {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
fn on_page(f: impl FnOnce(&mut Runtime, &Fixture) + Send + 'static) {
    thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let server = Fixture::new();
            let mut page = Runtime::new(&server.page(), "<title>initial</title>").unwrap();
            f(&mut page, &server)
        })
        .unwrap()
        .join()
        .unwrap()
}
fn evaluate(p: &mut Runtime, js: &str) -> String {
    let r=p.eval(&format!("globalThis.answer='pending';void (async()=>{{{js}}})().then(v=>answer=String(v),e=>answer=e.name)"));
    assert!(r.passed(), "{r:?}");
    let run = p.advance(2000, 256);
    assert!(run.passed(), "{run:?}");
    p.eval("answer").value
}
#[test]
fn v3_probes() {
    let v = cli(&["--check-v3"]);
    assert_eq!(v["passed"], 43);
    assert_eq!(v["total"], 43)
}
#[test]
fn process_policy_and_default_network() {
    let v = cli(&[
        "--sandbox-test",
        "--json",
        "--eval",
        "typeof process+','+typeof require",
    ]);
    assert_eq!(v["network"], true);
    assert_eq!(v["value"], "undefined,undefined");
    #[cfg(target_os = "linux")]
    assert_eq!(v["sandbox"], "linux-seccomp");
    #[cfg(windows)]
    assert_eq!(v["sandbox"], "windows-job-restricted-thread");
}
#[test]
fn page_navigation_classic_nested_module_and_gzip() {
    let host = Fixture::new();
    let out = cli(&["--open", &host.page(), "--json"]);
    assert_eq!(out["title"], "result 42", "{out}");
    assert_eq!(out["report"]["console"][0]["text"], "decoded");
    assert_eq!(host.log.lock().unwrap().len(), 5);
}
#[test]
fn open_without_scripting_and_offline_override() {
    let host = Fixture::new();
    let out = cli(&["--open", &host.page(), "--no-scripts", "--json"]);
    assert_eq!(out["title"], "page");
    let offline = cli(&[
        "--offline",
        "--url",
        &host.page(),
        "--eval",
        "void fetch('/gzip').catch(e=>document.title=e.name)",
        "--json",
    ]);
    assert_eq!(offline["network"], false);
    assert_eq!(offline["title"], "TypeError");
    assert!(
        !Command::new(CLI)
            .args(["--offline", "--open", &host.page()])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(host.log.lock().unwrap().len(), 1);
}
#[test]
fn cors_preflight_and_header_filter() {
    on_page(|p, s| {
        let other = Fixture::new();
        let js = format!(
            "const r=await fetch('{}/cors',{{method:'PUT',headers:{{'X-Waypoint':'ok'}},body:'sent'}});return [r.type,r.headers.get('x-visible'),r.headers.has('x-private'),await r.text()]",
            other.base
        );
        assert_eq!(evaluate(p, &js), "cors,yes,false,sent");
        let records = other.log.lock().unwrap();
        assert_eq!(records.len(), 2);
        assert!(
            records[0].starts_with("OPTIONS /cors")
                && records[0]
                    .to_ascii_lowercase()
                    .contains("access-control-request-headers: x-waypoint")
        );
        assert!(records[1].starts_with("PUT /cors") && records[1].contains(&s.base));
    })
}
#[test]
fn cors_denial_opaque_and_no_cross_origin_credentials() {
    on_page(|p, _| {
        let other = Fixture::new();
        for expr in [
            "'/private'",
            "'/wild',{credentials:'include'}",
            "'/private',{method:'PUT'}",
        ] {
            let js = format!(
                "return await fetch({})",
                expr.replacen("'/", &format!("'{}/", other.base), 1)
            );
            assert_eq!(evaluate(p, &js), "TypeError")
        }
        assert_eq!(
            evaluate(
                p,
                &format!(
                    "const r=await fetch('{}/private',{{mode:'no-cors'}});return [r.type,r.status,await r.text()]",
                    other.base
                )
            ),
            "opaque,0,"
        );
        assert!(
            !other
                .log
                .lock()
                .unwrap()
                .iter()
                .any(|s| s.starts_with("PUT"))
        );
    })
}
#[test]
fn script_headers_and_redirects_rechecked() {
    on_page(|p, s| {
        assert_eq!(evaluate(p, "return await fetch('/bad')"), "TypeError");
        assert_eq!(
            evaluate(
                p,
                "return (await fetch('/private',{headers:{Host:'fake',Cookie:'bad=1',Origin:'spoof','Sec-Example':'X'}})).status"
            ),
            "200"
        );
        let logs = s.log.lock().unwrap();
        let raw = logs[1].to_ascii_lowercase();
        assert!(
            !raw.contains("fake")
                && !raw.contains("bad=1")
                && !raw.contains("spoof")
                && !raw.contains("sec-example")
        );
    })
}
#[test]
fn worker_replies_after_transport_shutdown_and_has_no_dom() {
    on_page(|p, s| {
        assert_eq!(
            evaluate(
                p,
                "const reg=await navigator.serviceWorker.register('/worker.js');return reg.active.state"
            ),
            "activated"
        );
        p.set_network_enabled(false);
        assert_eq!(
            evaluate(p, "return await(await fetch('/cached')).text()"),
            "decoded"
        );
        assert_eq!(
            evaluate(p, "return await(await fetch('/probe')).text()"),
            "undefined,undefined"
        );
        assert_eq!(evaluate(p, "return await fetch('/miss')"), "TypeError");
        assert_eq!(s.log.lock().unwrap().len(), 2);
    })
}
#[test]
fn failed_install_and_scope_checks() {
    on_page(|p, _| {
        assert_eq!(
            evaluate(
                p,
                "return await navigator.serviceWorker.register('/fail.js')"
            ),
            "TypeError"
        );
        assert_eq!(
            evaluate(
                p,
                "return (await navigator.serviceWorker.getRegistrations()).length"
            ),
            "0"
        );
        assert_eq!(
            evaluate(
                p,
                "return await navigator.serviceWorker.register('https://other.invalid/worker.js')"
            ),
            "SecurityError"
        );
        let mut insecure = Runtime::new("http://public.example/", "").unwrap();
        assert_eq!(
            insecure.eval("typeof navigator.serviceWorker").value,
            "undefined"
        );
    })
}
#[test]
fn bounded_reader_chunks_and_cancel() {
    on_page(|p, _| {
        assert_eq!(
            evaluate(
                p,
                "const r=new Response('a'.repeat(40000));const reader=r.body.getReader();let n=0;for(;;){const v=await reader.read();if(v.done)break;n+=v.value.length}return n"
            ),
            "40000"
        );
        assert_eq!(
            evaluate(
                p,
                "const r=new Response('hi');const x=r.body.getReader();await x.cancel();return [r.bodyUsed,(await x.read()).done]"
            ),
            "true,true"
        );
    })
}
#[test]
fn websocket_echo_through_sandbox() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (s, _) = listener.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut socket = tungstenite::accept(s).unwrap();
        for _ in 0..2 {
            let data = socket.read().unwrap();
            socket.send(data).unwrap();
        }
        assert!(socket.read().unwrap().is_close());
        // A server can complete the closing handshake while flushing its echo.
        assert!(matches!(
            socket.flush(),
            Ok(()) | Err(tungstenite::Error::ConnectionClosed)
        ));
    });
    let result = cli(&[
        "--url",
        &format!("http://{addr}/"),
        "--json",
        "--advance-ms",
        "600",
        "--eval",
        r#"
    const ws=new WebSocket('/echo');
    ws.binaryType='arraybuffer';
    let received=[];
    ws.onopen=()=>{ws.send('text');ws.send(new Uint8Array([0,255,119]))};
    ws.onmessage=e=>{received.push(typeof e.data==='string'?e.data:new Uint8Array(e.data).join());if(received.length===2)ws.close(1000,'done')};
    ws.onclose=e=>document.title=[...received,e.code,e.wasClean].join('|');void 0"#,
    ]);
    server.join().unwrap();
    assert_eq!(result["title"], "text|0,255,119|1000|true", "{result}");
}
#[test]
fn offline_socket_fails_without_connecting() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let result = cli(&[
        "--url",
        &format!("http://{}/", listener.local_addr().unwrap()),
        "--offline",
        "--json",
        "--eval",
        "const ws=new WebSocket('/echo');ws.onerror=()=>document.title='blocked';void 0",
    ]);
    assert_eq!(result["title"], "blocked");
    assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock)
}
