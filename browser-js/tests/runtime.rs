use serde_json::json;
use std::thread;
use waypoint_js::{Engine, Limits, MAX_SOURCE, Report, check};

// The VM needs a large native stack on debug builds as well as on Windows.
fn run(test: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}
fn ok(report: Report) -> String {
    assert!(report.passed(), "{report:?}");
    report.value
}
fn fail(report: Report, expected: &str) {
    assert!(
        !report.passed() && report.errors.iter().any(|e| e.contains(expected)),
        "{report:?}"
    );
}
macro_rules! script {
    ($name:ident,$code:expr,$value:expr) => {
        #[test]
        fn $name() {
            run(|| assert_eq!(ok(Engine::new().unwrap().eval($code)), $value))
        }
    };
}
macro_rules! reject {
    ($name:ident,$code:expr,$error:expr) => {
        #[test]
        fn $name() {
            run(|| fail(Engine::new().unwrap().eval($code), $error))
        }
    };
}

script!(math, "6 * 7", "42");
script!(unicode, "'Hello ' + 'কলকাতা'", "Hello কলকাতা");
script!(
    strict,
    "(function(){'use strict';return this===undefined})()",
    "true"
);
script!(promise_resolve, "Promise.resolve(40).then(x=>x+2)", "42");
script!(
    async_array,
    "Array.fromAsync([1,Promise.resolve(2)],n=>n*2).then(a=>a.join())",
    "2,4"
);
script!(
    async_generator,
    "(async()=>{let s=0;async function* g(){yield 7;yield 8}for await(const n of g())s+=n;return s})()",
    "15"
);
script!(
    catch_late,
    "const a=Promise.reject('handled');queueMicrotask(()=>a.catch(()=>{})); 4",
    "4"
);
script!(
    promise_any,
    "Promise.any([Promise.reject(3),Promise.resolve(9)])",
    "9"
);
script!(
    temporal_zone,
    "Temporal.ZonedDateTime.from('2026-12-26T10:00:00[Asia/Kolkata]').offset",
    "+05:30"
);
script!(
    indian_groups,
    "Intl.NumberFormat('en-IN').format(12345678)",
    "1,23,45,678"
);
script!(
    independent_host,
    "[typeof document,typeof fetch,typeof process,typeof require].join()",
    "undefined,undefined,undefined,undefined"
);
script!(
    hex_and_base64,
    "Uint8Array.fromHex('ff0012').toBase64()",
    "/wAS"
);
script!(
    url_alphabet,
    "Uint8Array.fromBase64('-_8',{alphabet:'base64url'}).toBase64({alphabet:'base64url',omitPadding:true})",
    "-_8"
);
script!(
    subarray_view,
    "Uint8Array.fromHex('10203040').subarray(1,3).toHex()",
    "2030"
);
script!(
    partial_base64,
    "Uint8Array.fromBase64(' YWJj Z ',{lastChunkHandling:'stop-before-partial'}).toHex()",
    "616263"
);
script!(loose_bits, "Uint8Array.fromBase64('Zh==').toHex()", "66");
script!(
    set_from_hex,
    "let a=new Uint8Array(2);let r=a.setFromHex('abcdef');[a.toHex(),r.read,r.written].join()",
    "abcd,4,2"
);
script!(
    set_partial,
    "let a=new Uint8Array(4);let r=a.setFromBase64('QUJDREVG');[a.toHex(),r.read,r.written].join()",
    "41424300,4,3"
);
script!(
    set_first_error,
    "let a=new Uint8Array(4);try{a.setFromHex('aaFFxx00')}catch{}a.toHex()",
    "aaff0000"
);
script!(
    zip_shortest,
    "JSON.stringify(Iterator.zip([[1,2],['a']]).toArray())",
    "[[1,\"a\"]]"
);
script!(
    zip_longest,
    "JSON.stringify(Iterator.zip([[1,2],[3]],{mode:'longest',padding:['x','y']}).toArray())",
    "[[1,3],[2,\"y\"]]"
);
script!(zip_empty, "Iterator.zip([]).next().done", "true");
script!(
    zip_closes,
    "let n=0;function* g(){try{yield 1;yield 2}finally{n++}}let z=Iterator.zip([g(),g()]);z.next();z.return();z.return();n",
    "2"
);
script!(
    zip_lazy,
    "let n=0;function* g(){n++;yield 4}let z=Iterator.zip([g()]);let x=n;z.next();x+':'+n",
    "0:1"
);
script!(
    dispose_order,
    "let s=new DisposableStack(),a=[];s.defer(()=>a.push(3));s.use({[Symbol.dispose](){a.push(2)}});s.adopt(1,n=>a.push(n));s.dispose();s.dispose();a.join()",
    "1,2,3"
);
script!(
    dispose_move,
    "let s=new DisposableStack(),x=0;s.defer(()=>x++);let t=s.move();s.dispose();t.dispose();[x,s.disposed,t.disposed].join()",
    "1,true,true"
);
script!(
    dispose_reentrant,
    "let s=new DisposableStack(),n=0;s.defer(()=>{s.dispose();n++});s.dispose();n",
    "1"
);
script!(
    dispose_errors,
    "let s=new DisposableStack(),r;s.defer(()=>{throw 1});s.defer(()=>{throw 2});try{s.dispose()}catch(e){r=[e.name,e.error,e.suppressed]}r.join()",
    "SuppressedError,1,2"
);
script!(
    no_gc_loss,
    "(()=>{let a=new Uint8Array([1,2,3]);return a.reduce((x,y)=>x+y)})()",
    "6"
);
reject!(syntax, "const =", "SyntaxError");
reject!(runtime, "null.z", "TypeError");
reject!(
    promise_failure,
    "Promise.reject('bad'); 4",
    "Unhandled rejection"
);
reject!(
    async_failure,
    "(async()=>{throw new Error('async failed')})()",
    "async failed"
);
reject!(bad_microtask, "queueMicrotask(3)", "TypeError");
reject!(bad_hex, "Uint8Array.fromHex('f1x')", "SyntaxError");
reject!(bad_base64, "Uint8Array.fromBase64('a')", "SyntaxError");
reject!(
    strict_bits,
    "Uint8Array.fromBase64('Zh==',{lastChunkHandling:'strict'})",
    "SyntaxError"
);
reject!(
    bad_alphabet,
    "Uint8Array.fromBase64('ABCD',{alphabet:'other'})",
    "TypeError"
);
reject!(
    typed_array_only,
    "Uint8Array.prototype.toHex.call(new Int8Array(2))",
    "TypeError"
);
reject!(
    transferred_view,
    "const b=new Uint8Array(8); b.buffer.transfer(); b.toHex()",
    "TypeError"
);
reject!(
    zip_unequal,
    "Iterator.zip([[1],[2,3]],{mode:'strict'}).toArray()",
    "TypeError"
);
reject!(
    reuse_closed,
    "let s=new DisposableStack();s.dispose();s.use({})",
    "ReferenceError"
);
reject!(oversized_buffer, "new ArrayBuffer(67108865)", "RangeError");

#[test]
fn state_and_disposal() {
    run(|| {
        let mut a = Engine::new().unwrap();
        let mut b = Engine::new().unwrap();
        ok(a.eval("const o={x:42};globalThis.n=7;"));
        a.collect_garbage();
        assert_eq!(ok(a.eval("o.x+n")), "49");
        assert_eq!(ok(b.eval("typeof n + typeof o")), "undefinedundefined");
    })
}
#[test]
fn host_data_is_not_code() {
    run(|| {
        let mut a = Engine::new().unwrap();
        ok(a.eval("function display(arg){return arg.text}"));
        let text = "');throw new Error('oops');//";
        assert_eq!(ok(a.call("display", &[json!({"text":text})])), text);
        fail(a.call("absent", &[]), "not callable");
    })
}
#[test]
fn promise_queue_order() {
    run(|| {
        let mut a = Engine::new().unwrap();
        let r=a.eval("console.log('0');Promise.resolve().then(()=>{console.log('1');queueMicrotask(()=>console.log('3'))});queueMicrotask(()=>console.log('2'))");
        assert!(r.passed());
        assert_eq!(
            r.console
                .iter()
                .map(|v| v.text.as_str())
                .collect::<Vec<_>>(),
            ["0", "1", "2", "3"]
        );
        assert!(a.eval("42").console.is_empty());
    })
}
#[test]
fn errors_preserve_jobs() {
    run(|| {
        let mut a = Engine::new().unwrap();
        let r=a.eval("queueMicrotask(()=>{throw new Error('job')});queueMicrotask(()=>console.warn('still here'));throw new Error('main')");
        assert_eq!(r.errors.len(), 2);
        assert_eq!(r.console[0].text, "still here");
        assert_eq!(ok(a.eval("9")), "9");
    })
}
#[test]
fn console_bound() {
    run(|| {
        let r = Engine::new()
            .unwrap()
            .eval("for(let i=0;i<620;i++) console.log(i)");
        assert_eq!((r.console.len(), r.dropped_messages), (512, 108));
    })
}
#[test]
fn budgets() {
    run(|| {
        let mut a = Engine::for_page(
            "https://site.test/start",
            Limits {
                loop_iterations: 40,
                recursion: 30,
                jobs: 80,
            },
        )
        .unwrap();
        fail(a.eval("while(true){}"), "RuntimeLimit");
        fail(a.eval("function f(){return f()} f()"), "RuntimeLimit");
        fail(
            a.eval("const loop=()=>queueMicrotask(loop);loop()"),
            "job limit",
        );
        assert_eq!(ok(a.eval("Promise.resolve(42)")), "42");
    })
}
#[test]
fn inputs() {
    run(|| {
        assert!(Engine::for_page("file:///root", Limits::default()).is_err());
        assert!(Engine::for_page("https://user@host.test/", Limits::default()).is_err());
        let huge = " ".repeat(MAX_SOURCE + 1);
        assert!(check(&huge, false).is_err());
        let mut a = Engine::new().unwrap();
        fail(a.eval(&huge), "Source exceeds");
        assert!(a.register("a", &huge).is_err());
    })
}
#[test]
fn parse_only() {
    run(|| {
        assert!(check("throw 1", false).is_ok());
        assert!(check("export const x=1", true).is_ok());
        assert!(check("export const x=1", false).is_err());
        assert!(check("if(", false).is_err());
    })
}
#[test]
fn syntax_does_not_break_next_script() {
    run(|| {
        let mut a = Engine::new().unwrap();
        fail(a.eval("let = ;"), "Syntax");
        assert_eq!(ok(a.eval("5*9")), "45");
    })
}
#[test]
fn dynamic_import_base() {
    run(|| {
        let mut a = Engine::new().unwrap();
        a.register("/scripts/m.js", "export default 22").unwrap();
        assert_eq!(
            ok(a.eval_at("/scripts/test.js", "import('./m.js').then(m=>m.default)")),
            "22"
        );
    })
}
#[test]
fn json_module() {
    run(|| {
        let mut a = Engine::new().unwrap();
        a.register("./d.json", r#"{"v":42}"#).unwrap();
        a.register(
            "./e.mjs",
            "import d from './d.json' with {type:'json'};globalThis.answer=d.v",
        )
        .unwrap();
        ok(a.module("./e.mjs"));
        assert_eq!(ok(a.eval("answer")), "42");
    })
}
#[test]
fn cached_module() {
    run(|| {
        let mut a = Engine::new().unwrap();
        a.register("a.mjs", "globalThis.n=(globalThis.n??0)+1;export default n")
            .unwrap();
        assert!(a.register("a.mjs", "export default 5").is_err());
        a.register("b.mjs","import a from './a.mjs';import b from './dir/../a.mjs';globalThis.x=a+b+await Promise.resolve(2)").unwrap();
        ok(a.module("b.mjs"));
        ok(a.module("b.mjs"));
        assert_eq!(ok(a.eval("x+':'+n")), "4:1");
    })
}
#[test]
fn cycle() {
    run(|| {
        let mut a = Engine::new().unwrap();
        a.register(
            "/a.mjs",
            "import {b} from './b.mjs';export function a(){return 21}globalThis.n=b()",
        )
        .unwrap();
        a.register(
            "/b.mjs",
            "import {a} from './a.mjs';export function b(){return a()*2}",
        )
        .unwrap();
        ok(a.module("/a.mjs"));
        assert_eq!(ok(a.eval("n")), "42");
    })
}
#[test]
fn module_meta() {
    run(|| {
        let mut a = Engine::for_page("https://site.test/page", Limits::default()).unwrap();
        a.register("src/m.js", "globalThis.url=import.meta.url")
            .unwrap();
        ok(a.module("src/m.js"));
        assert_eq!(ok(a.eval("url")), "https://site.test/src/m.js");
    })
}
#[test]
fn module_failures() {
    run(|| {
        for (code, reason) in [
            ("import 'bare'", "Unsupported module"),
            ("import './missing.js'", "No module registered"),
            ("import './data.json'", "JSON modules require"),
            ("throw new Error('not ok')", "not ok"),
            ("await new Promise(()=>{})", "did not settle"),
            (
                "import 'https://example.com/mod.js'",
                "No module registered",
            ),
        ] {
            let mut a = Engine::new().unwrap();
            a.register("m.js", code).unwrap();
            fail(a.module("m.js"), reason);
        }
    })
}
#[test]
fn pending_is_visible() {
    run(|| {
        let mut a = Engine::new().unwrap();
        let pending = a.eval("new Promise(()=>{})");
        assert_eq!(pending.kind, "pending");
    })
}
#[test]
fn builtin_check() {
    run(|| waypoint_js::self_test().unwrap())
}
