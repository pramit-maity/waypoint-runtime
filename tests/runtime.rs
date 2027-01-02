use std::{fs, process::Command, thread};
use waypoint_runtime::{Resource, Runtime};
const BASE: &str = "https://example.org/site/page.html";
const CLI: &str = env!("CARGO_BIN_EXE_waypoint-runtime");
fn page(html: &str) -> Runtime {
    Runtime::new(BASE, html).unwrap()
}
fn run(f: impl FnOnce(&mut Runtime) + Send + 'static) {
    thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || f(&mut page(include_str!("fixture.html"))))
        .unwrap()
        .join()
        .unwrap()
}
fn value(r: &mut Runtime, code: &str) -> String {
    let result = r.eval(code);
    assert!(result.passed(), "{code} -> {result:?}");
    result.value
}
#[test]
fn matching_probes() {
    let o = Command::new(CLI).arg("--compare").output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 132);
    for item in cases {
        assert_eq!(item["pass"], true, "{item}")
    }
    assert!(o.status.success())
}
#[test]
fn built_in_smoke_test() {
    let o = Command::new(CLI).arg("--self-test").output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(o.stdout.starts_with(b"PASS"))
}
#[test]
fn cli_parse_opt_in_and_no_overwrite() {
    let path = std::env::temp_dir().join(format!("waypoint-{}-snapshot.html", std::process::id()));
    let o = Command::new(CLI)
        .args([
            "examples/data.html",
            "--eval",
            "document.querySelector('output').textContent",
            "--json",
            "--out",
        ])
        .arg(&path)
        .output()
        .unwrap();
    assert!(o.status.success());
    let report: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(report["value"], "Waiting");
    let before = fs::read(&path).unwrap();
    let o = Command::new(CLI)
        .args(["--demo", "--out"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert_eq!(before, fs::read(&path).unwrap());
    fs::remove_file(path).unwrap()
}
#[test]
fn one_shot_lifecycle_and_scripts() {
    run(|_| {
        let mut r = page(
            r#"<script id='initial'>
 var log=[document.readyState,document.currentScript.id];
 document.addEventListener('DOMContentLoaded',()=>log.push(document.readyState));
 window.addEventListener('load',()=>log.push(document.readyState));
 Promise.resolve().then(()=>log.push('micro'));
 </script><script type='application/json'>throw 'bad'</script>
 <script nomodule>throw Error()</script><script>log.push('second')</script>"#,
        );
        assert_eq!(value(&mut r, "typeof log"), "undefined");
        let result = r.start();
        assert!(result.passed(), "{result:?}");
        assert_eq!(
            value(&mut r, "log.join()"),
            "loading,initial,micro,second,interactive,complete"
        );
        assert!(!r.start().passed());
        assert_eq!(value(&mut r, "document.currentScript===null"), "true")
    })
}
#[test]
fn external_classic_and_defer() {
    run(|_| {
        let mut r = page(
            r#"<script defer src="delayed.js"></script><script src="start.js"></script><script>log.push(2)</script>"#,
        );
        r.register_resource("start.js", Resource::new("text/javascript", "var log=[1]"))
            .unwrap();
        r.register_resource(
            "delayed.js",
            Resource::new("application/javascript", "log.push(document.readyState)"),
        )
        .unwrap();
        let result = r.start();
        assert!(result.passed(), "{result:?}");
        assert_eq!(value(&mut r, "log.join()"), "1,2,interactive")
    })
}
#[test]
fn modules_share_cache_and_document() {
    run(|_| {
        let mut r = page(
            r#"<script type="module" src="./first.js"></script><script type="module">import {answer} from './lib.js';document.title=String(answer+1)</script>"#,
        );
        r.register_module(
            "./first.js",
            "import {answer} from './lib.js';globalThis.x=answer",
        )
        .unwrap();
        r.register_module(
            "./lib.js",
            "globalThis.loaded=(globalThis.loaded||0)+1; export const answer=42",
        )
        .unwrap();
        let result = r.start();
        assert!(result.passed(), "{result:?}");
        assert_eq!(value(&mut r, "[x,loaded,document.title].join()"), "42,1,43")
    })
}
#[test]
fn script_failure_does_not_stop_page() {
    run(|_| {
        let mut r = page(
            r#"<script src="/missing.js"></script><script>throw new Error('testing')</script><script>document.title='recovered'</script>"#,
        );
        r.set_network_enabled(false);
        let result = r.start();
        assert_eq!(result.errors.len(), 2, "{result:?}");
        assert_eq!(r.title(), "recovered");
        assert_eq!(value(&mut r, "document.readyState"), "complete")
    })
}
#[test]
fn task_microtask_and_timer_order() {
    run(|r| {
        value(
            r,
            "var log=[];setTimeout((x)=>{log.push(x);queueMicrotask(()=>log.push(2))},4,1);setTimeout(()=>log.push(3),4);queueMicrotask(()=>log.push(0));",
        );
        assert_eq!(r.advance(3, 100).tasks, 0);
        assert_eq!(value(r, "log.join()"), "0");
        assert_eq!(r.advance(1, 2).tasks, 2);
        assert_eq!(value(r, "log.join()"), "0,1,2,3")
    })
}
#[test]
fn interval_cancel_from_callback_and_frame_time() {
    run(|r| {
        value(
            r,
            "var times=[];const h=setInterval(()=>{times.push(performance.now());if(times.length===3)clearInterval(h)},5);requestAnimationFrame(t=>times.push(t));let j=requestAnimationFrame(()=>times.push(-1));cancelAnimationFrame(j);",
        );
        let result = r.advance(50, 4);
        assert!(result.passed(), "{result:?}");
        assert_eq!(result.remaining, 0);
        assert_eq!(value(r, "times.join()"), "5,10,15,16")
    })
}
#[test]
fn retains_tasks_when_budget_reached() {
    run(|r| {
        value(r, "var n=0;var h=setInterval(()=>n++,2)");
        let result = r.advance(1000, 3);
        assert!(!result.passed());
        assert_eq!((result.tasks, result.clock_ms, result.remaining), (3, 6, 1));
        assert_eq!(r.advance(4, 2).tasks, 2);
        assert_eq!(value(r, "clearTimeout(h);n"), "5");
        assert_eq!(r.pending_tasks(), 0)
    })
}
#[test]
fn task_error_does_not_discard_next_task() {
    run(|r| {
        value(
            r,
            "var n=0;setTimeout(()=>{throw Error('test')});setTimeout(()=>n++)",
        );
        let result = r.advance(0, 8);
        assert_eq!(result.errors.len(), 1);
        assert_eq!(value(r, "n"), "1")
    })
}
#[test]
fn delayed_fetch_and_gc() {
    run(|r| {
        let mut response = Resource::new("application/json", r#"{"answer":42}"#);
        response.delay_ms = 25;
        r.register_resource("./item", response).unwrap();
        value(
            r,
            "var text='waiting';fetch('item#foo').then(x=>x.json()).then(data=>text=data.answer);void 0",
        );
        r.collect_garbage();
        assert_eq!(r.advance(24, 8).remaining, 1);
        assert_eq!(value(r, "text"), "waiting");
        assert_eq!(r.advance(1, 8).remaining, 0);
        assert_eq!(value(r, "text"), "42")
    })
}
#[test]
fn abort_before_delivery_and_dont_cancel_fetch_by_timer_id() {
    run(|r| {
        let mut response = Resource::new("text/plain", "ok");
        response.delay_ms = 5000;
        r.register_resource("/slow", response).unwrap();
        value(
            r,
            "var msg='';const ctl=new AbortController();fetch('/slow',{signal:ctl.signal}).catch(e=>msg=e);clearTimeout(1);void 0",
        );
        assert_eq!(r.pending_tasks(), 1);
        value(r, "ctl.abort('stop')");
        assert_eq!(r.pending_tasks(), 0);
        assert_eq!(value(r, "msg"), "stop")
    })
}
#[test]
fn request_policy_and_missing_resources() {
    run(|r| {
        r.set_network_enabled(false);
        value(
            r,
            "var failed=[];for(const [url,opts] of [['https://other.org'],['/missing'],['/path',{method:'POST'}]])fetch(url,opts).catch(e=>failed.push(e.name))",
        );
        let result = r.advance(1, 10);
        assert!(result.passed(), "{result:?}");
        assert_eq!(value(r, "failed.join()"), "TypeError,TypeError,TypeError");
        for url in [
            "https://other.org/x",
            "https://user@example.org/",
            "file:///a",
        ] {
            assert!(
                r.register_resource(url, Resource::new("text/plain", ""))
                    .is_err()
            )
        }
        assert!(r.register_module("https://other.org/x", "").is_err())
    })
}
#[test]
fn response_status_and_limits() {
    run(|r| {
        let mut response = Resource::new("text/plain", "gone");
        response.status = 404;
        r.register_resource("/gone", response.clone()).unwrap();
        assert!(r.register_resource("/gone#same", response.clone()).is_err());
        value(
            r,
            "var status;fetch('/gone').then(r=>status=[r.status,r.ok,r.headers.get('content-type')].join());void 0",
        );
        assert!(r.advance(0, 1).passed());
        assert_eq!(value(r, "status"), "404,false,text/plain");
        response.status = 204;
        assert!(r.register_resource("/bad", response).is_err());
        assert!(
            r.register_resource("/big", Resource::new("text/plain", "x".repeat(4194305)))
                .is_err()
        )
    })
}
#[test]
fn host_click_and_disabled_button() {
    run(|r| {
        value(
            r,
            "var counter=0;const b=document.getElementById('go');b.onclick=()=>{counter++;b.click()}",
        );
        assert!(r.click("#go").passed());
        assert_eq!(value(r, "b.disabled=true;counter"), "1");
        assert!(r.click("button").passed());
        assert_eq!(value(r, "counter"), "1");
        assert!(!r.click("[").passed());
        assert!(!r.click("missing").passed())
    })
}
#[test]
fn handler_failure_does_not_break_dispatch() {
    run(|r| {
        value(
            r,
            "var count=0;const btn=document.getElementById('go');btn.addEventListener('click',()=>{throw Error('handler')},{once:true});btn.addEventListener('click',()=>count++)",
        );
        assert!(!r.click("#go").passed());
        assert!(r.click("#go").passed());
        assert_eq!(value(r, "count"), "2")
    })
}
#[test]
fn observer_reentry_and_detached_node() {
    run(|r| {
        value(
            r,
            "const t=document.querySelector('button');var rounds=0;const mo=new MutationObserver(()=>{if(++rounds===1)t.title='again'});mo.observe(t,{attributes:true});t.remove();t.title='first';",
        );
        r.collect_garbage();
        assert_eq!(
            value(r, "[rounds,t.isConnected,t.textContent,t.title].join()"),
            "2,false,Run,again"
        )
    })
}
#[test]
fn repeated_mutations_consistent() {
    run(|r| {
        value(
            r,
            "const out=document.querySelector('output');const list=out.children;for(let i=0;i<1000;i++){const n=document.createElement('b');n.dataset.idx=i;out.replaceChildren(n);if(list[0]!==n || list.length!==1)throw Error(i)}",
        );
        r.collect_garbage();
        assert_eq!(value(r, "list[0].dataset.idx"), "999");
        assert_eq!(r.html().matches("data-idx=").count(), 1)
    })
}
#[test]
fn base_url_and_location() {
    run(|_| {
        let mut r = page("<base href='/static/'><a href='next'>link</a>");
        assert_eq!(value(&mut r, "location.href"), BASE);
        assert_eq!(
            value(&mut r, "document.baseURI"),
            "https://example.org/static/"
        );
        assert_eq!(
            value(&mut r, "document.querySelector('a').href"),
            "https://example.org/static/next"
        )
    })
}
#[test]
fn input_limits() {
    run(|_| {
        assert!(Runtime::new(BASE, &"a".repeat(4194305)).is_err());
        assert!(Runtime::new(BASE, &"<div>".repeat(530)).is_err());
        assert!(Runtime::new("bad url", "hello").is_err());
        assert!(!page(&"<script></script>".repeat(513)).start().passed());
    })
}
#[test]
fn isolated_instances() {
    run(|r| {
        value(
            r,
            "globalThis.secret=42;setTimeout(()=>document.title='changed',10)",
        );
        for _ in 0..20 {
            let mut next = page("<title>new</title>");
            assert_eq!(value(&mut next, "typeof secret"), "undefined");
            assert_eq!(next.pending_tasks(), 0);
            next.collect_garbage();
        }
        assert!(r.advance(10, 1).passed());
        assert_eq!(r.title(), "changed")
    })
}
#[test]
fn ready_state_events_straddle_defer() {
    run(|_| {
        let mut r = page(
            r#"<script>var phases=[];document.addEventListener('readystatechange',()=>phases.push(document.readyState));document.addEventListener('DOMContentLoaded',()=>phases.push('DOM'));window.addEventListener('load',()=>phases.push('load'))</script><script defer src="/d.js"></script>"#,
        );
        r.register_resource(
            "/d.js",
            Resource::new("text/javascript", "phases.push('defer')"),
        )
        .unwrap();
        assert!(r.start().passed());
        assert_eq!(
            value(&mut r, "phases.join()"),
            "interactive,defer,DOM,complete,load"
        )
    })
}
#[test]
fn reject_deep_and_overlarge_markup_before_replacement() {
    run(|r| {
        value(r, "const b=document.getElementById('go')");
        for html in ["'<i>'.repeat(520)", "'<br>'.repeat(100001)"] {
            let report = r.eval(&format!("b.innerHTML={html}"));
            assert!(!report.passed(), "{report:?}");
            assert_eq!(value(r, "b.textContent"), "Run");
        }
        assert_eq!(
            value(
                r,
                "b.innerHTML='<strong>next</strong>';b.firstChild.textContent"
            ),
            "next"
        )
    })
}

#[test]
fn media_element_types_and_codec_selection() {
    run(|r| {
        assert_eq!(
            value(
                r,
                r#"let clip=document.createElement("video"); let track=document.createElement("audio"); [clip instanceof HTMLVideoElement,clip instanceof HTMLMediaElement,track instanceof HTMLAudioElement,track instanceof HTMLElement].join(",")"#
            ),
            "true,true,true,true"
        );
        assert_eq!(
            value(
                r,
                r#"clip.canPlayType('video/mp4; codecs="avc1.42E01E, mp4a.40.2"')"#
            ),
            "maybe"
        );
        assert_eq!(
            value(r, r#"clip.canPlayType('video/mp4; codecs="hvc1"')"#),
            ""
        );
        assert_eq!(
            value(r, r#"track.canPlayType('audio/ogg; codecs="vorbis"')"#),
            "probably"
        );
        assert_eq!(
            value(r, r#"track.canPlayType('audio/ogg; codecs="opus"')"#),
            ""
        );
    })
}
#[test]
fn media_properties_reach_snapshot() {
    run(|r| {
        assert_eq!(
            value(
                r,
                r#"let v=document.createElement("video");v.controls=true;v.loop=true;v.loop=false;v.defaultMuted=true;v.playsInline=true;v.poster="poster.jpg";document.body.appendChild(v); [v.hasAttribute("controls"),v.hasAttribute("loop"),v.hasAttribute("muted"),v.hasAttribute("playsinline"),v.poster.endsWith("/poster.jpg")].join(",")"#
            ),
            "true,false,true,true,true"
        );
        assert_eq!(
            value(
                r,
                r#"let denied=""; v.play().catch(e=>denied=e.name); "handled""#
            ),
            "handled"
        );
        assert_eq!(value(r, "denied"), "NotAllowedError");
    })
}
