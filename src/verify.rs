//! Reproduce the browser comparison over an ephemeral loopback origin.
use serde_json::{Value, json};
use std::{
    net::{TcpListener, TcpStream},
    sync::mpsc,
    thread,
    time::Duration,
};
use waypoint_runtime::{Resource, Runtime};

#[path = "../tests/support/fixture_server.rs"]
mod fixture_server;
struct Server {
    addr: std::net::SocketAddr,
    stop: mpsc::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Server {
    fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let addr = listener.local_addr()?;
        let (stop, rx) = mpsc::channel();
        let worker = thread::Builder::new().spawn(move || {
            for s in listener.incoming() {
                if rx.try_recv().is_ok() {
                    break;
                }
                let Ok(stream) = s else { break };
                let _ = fixture_server::serve(stream, false);
            }
        })?;
        Ok(Self {
            addr,
            stop,
            worker: Some(worker),
        })
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_secs(1));
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
fn evaluate(addr: &str, body: &str) -> Result<Value, String> {
    let mut page = Runtime::new(addr, include_str!("../tests/fixture.html"))?;
    page.register_resource(
        "/supplied.json",
        Resource::new("application/json", r#"{"n":42}"#),
    )?;
    if !page.network_enabled() {
        return Err("Expected networking by default".into());
    }
    let start = page.start();
    if !start.passed() {
        return Err(start.errors.join("\n"));
    }
    let script = format!(
        "void (async()=>{{{}\n{}\n}})().then(v=>({{value:v===undefined?{{undefined:true}}:v}}),e=>({{error:e.name||String(e)}})).then(r=>globalThis.__auditValue=JSON.stringify(r))",
        include_str!("../tests/prelude.js"),
        body
    );
    let run = page.eval(&script);
    if !run.passed() {
        return Err(run.errors.join("\n"));
    }
    let pending = page.advance(1000, 256);
    if !pending.passed() {
        return Err(pending.errors.join("\n"));
    }
    let value = page.eval("globalThis.__auditValue");
    if !value.passed() || value.kind != "string" {
        return Err(format!("Result did not settle: {value:?}"));
    }
    serde_json::from_str(&value.value).map_err(|e| e.to_string())
}
pub fn run() -> Result<bool, String> {
    let host = Server::start().map_err(|e| e.to_string())?;
    let addr = format!("http://{}/fixture.html", host.addr);
    let mut tests: Vec<Value> =
        serde_json::from_str(include_str!("../tests/extended.json")).map_err(|e| e.to_string())?;
    let additional: Vec<Value> =
        serde_json::from_str(include_str!("../tests/followup.json")).map_err(|e| e.to_string())?;
    let size = tests.len();
    tests.extend(additional);
    let mut chromium = 0;
    let mut passed = 0;
    let mut fixed = 0;
    let mut rows = vec![];
    for (i, t) in tests.iter().enumerate() {
        let observed = evaluate(&addr, t["body"].as_str().ok_or("Expected JS body")?)
            .unwrap_or_else(|e| json!({"harnessError":e}));
        let ok = t["reference"] == observed;
        let chromium_ref = t.get("chromium").unwrap_or(&t["reference"]);
        chromium += usize::from(&observed == chromium_ref);
        passed += usize::from(ok);
        if i < size && ok && t["original"] != t["reference"] {
            fixed += 1
        }
        rows.push(json!({"name":t["name"],"area":t["area"],"result":observed,"reference":t["reference"],"chromium_reference":chromium_ref,"pass":ok}));
    }
    println!(
        "{}",
        json!({"passed":passed,"firefox_matches":passed,"chromium_matches":chromium,"total":tests.len(),"regressions_fixed":fixed,"cases":rows})
    );
    Ok(tests.len() == passed)
}

pub fn features() -> Result<bool, String> {
    let host = Server::start().map_err(|e| e.to_string())?;
    let addr = format!("http://{}/fixture.html", host.addr);
    let tests: Vec<Value> =
        serde_json::from_str(include_str!("../tests/features.json")).map_err(|e| e.to_string())?;
    let mut results = vec![];
    let mut passed = 0;
    for t in &tests {
        let result = evaluate(&addr, t["body"].as_str().ok_or("Expected test")?)
            .unwrap_or_else(|e| json!({"harnessError":e}));
        let ok = result == json!({"value":true});
        passed += usize::from(ok);
        results.push(json!({"name":t["name"],"area":t["area"],"result":result,"pass":ok}));
    }
    println!(
        "{}",
        json!({"passed":passed,"total":tests.len(),"cases":results})
    );
    Ok(passed == tests.len())
}
