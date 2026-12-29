use std::{io::ErrorKind, net::TcpListener, process::Command, thread};
use waypoint_runtime::{Resource, Runtime};

const CLI: &str = env!("CARGO_BIN_EXE_waypoint-runtime");

fn on_page(f: impl FnOnce(&mut Runtime, &TcpListener) + Send + 'static) {
    thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            listener.set_nonblocking(true).unwrap();
            let mut page = Runtime::new(
                &format!("http://{}/", listener.local_addr().unwrap()),
                include_str!("fixture.html"),
            )
            .unwrap();
            f(&mut page, &listener)
        })
        .unwrap()
        .join()
        .unwrap()
}

fn outcome(page: &mut Runtime, script: &str) -> String {
    let run=page.eval(&format!("globalThis.answer='pending';void (async()=>{{{script}}})().then(x=>answer=String(x),e=>answer=e.name)"));
    assert!(run.passed(), "{run:?}");
    let tasks = page.advance(1000, 128);
    assert!(tasks.passed(), "{tasks:?}");
    page.eval("answer").value
}

#[test]
fn extended_comparison_with_local_server() {
    let out = Command::new(CLI).arg("--verify").output().unwrap();
    assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["cases"].as_array().unwrap().len(), 132);
    assert_eq!(report["passed"], 132);
    assert_eq!(report["regressions_fixed"], 35);
    assert_eq!(report["firefox_matches"], 132);
    assert_eq!(report["chromium_matches"], 131);
}
#[test]
fn network_needs_explicit_origin() {
    let out = Command::new(CLI)
        .args(["--allow-network", "--eval", "1"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--url"));
}
#[test]
fn rejected_requests_never_reach_a_socket() {
    on_page(|p, listener| {
        assert!(p.network_enabled());
        p.set_network_enabled(false);
        assert!(!p.network_enabled());
        assert_eq!(outcome(p, "return await fetch('/x')"), "TypeError");
        p.set_network_enabled(true);
        for script in [
            "return await fetch(location.href.replace('127.0.0.1','localhost'))",
            "return await fetch(location.href.replace('http://','http://user@'))",
            "return await fetch('/x',{method:'GET',body:'invalid'})",
            "return await fetch('/x',{method:'CONNECT'})",
        ] {
            assert_eq!(outcome(p, script), "TypeError")
        }
        assert_eq!(
            outcome(
                p,
                "const a=new AbortController();const req=fetch('/x',{signal:a.signal});a.abort();return await req"
            ),
            "AbortError"
        );
        p.set_network_enabled(false);
        assert_eq!(outcome(p, "return await fetch('/x')"), "TypeError");
        assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    });
}
#[test]
fn registered_resource_keeps_priority_while_online() {
    on_page(|p, listener| {
        p.set_network_enabled(true);
        p.register_resource("/cached", Resource::new("text/plain", "cached text"))
            .unwrap();
        assert_eq!(
            outcome(p, "return await (await fetch('/cached')).text()"),
            "cached text"
        );
        assert_eq!(
            outcome(
                p,
                "const r=await fetch('/cached',{method:'HEAD'});return [r.status,await r.text(),r.bodyUsed]"
            ),
            "200,,false"
        );
        assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    });
}

#[test]
fn multipart_snapshot_normalizes_lines_and_escapes_names() {
    on_page(|p, _| {
        assert_eq!(
            outcome(
                p,
                r#"const f=new FormData();f.append('a"b','α\nβ');const r=new Response(f);f.set('a"b','later');
        const ct=r.headers.get('content-type');const b=ct.split('boundary=')[1];
        return ct.startsWith('multipart/form-data; boundary=') && b.length>24 &&
        await r.text()==='--'+b+'\r\nContent-Disposition: form-data; name="a%22b"\r\n\r\nα\r\nβ\r\n--'+b+'--\r\n'"#
            ),
            "true"
        );
    });
}
#[test]
fn live_query_values_survive_mutation_and_gc() {
    on_page(|p, _| {
        assert!(p.eval("const u=new URL('https://site.example/?a=1&b=2');const it=u.searchParams.values();it.next()").passed());
        p.collect_garbage();
        assert_eq!(
            outcome(
                p,
                "u.href='https://site.example/?x=1&y=42';return it.next().value"
            ),
            "42"
        );
        assert_eq!(
            outcome(
                p,
                "const params=new URLSearchParams({a:1,b:2});let s='';params.forEach((v,k)=>{s+=v;if(k==='a'){params.set('b','3');params.append('c','7')}});return s"
            ),
            "137"
        );
    });
}
#[test]
fn canceled_submit_click_and_nested_reset() {
    on_page(|p, _| {
        assert_eq!(
            outcome(
                p,
                r#"const f=document.createElement('form');
        document.body.append(f);f.innerHTML='<input value="x"><button>Go</button>';
        let hits=0;f.onsubmit=e=>{hits++;e.preventDefault()};f.lastChild.onclick=e=>e.preventDefault();f.lastChild.click();
        f.onreset=()=>{hits++;f.reset()};f.firstChild.value='y';f.reset();return [hits,f.firstChild.value]"#
            ),
            "1,x"
        );
    });
}
