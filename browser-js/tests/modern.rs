//! Regression cases for v2. The engine runs on a dedicated, large-stack thread like the CLI.
use std::thread;
use waypoint_js::{Engine, Limits};

fn run(f: impl FnOnce(&mut Engine) + Send + 'static) {
    thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let mut e = Engine::new().unwrap();
            f(&mut e);
        })
        .unwrap()
        .join()
        .unwrap();
}
fn expect(e: &mut Engine, source: &str, expected: &str) {
    let r = e.eval(source);
    assert!(r.passed(), "{source} {r:?}");
    assert_eq!(r.value, expected, "{source}");
}
macro_rules! js {
    ($name:ident,$src:expr,$expected:expr) => {
        #[test]
        fn $name() {
            run(|e| expect(e, $src, $expected))
        }
    };
}
macro_rules! error {
    ($name:ident,$src:expr,$expected:expr) => {
        #[test]
        fn $name() {
            run(|e| {
                let r = e.eval($src);
                assert!(
                    !r.passed() && r.errors.join(" ").contains($expected),
                    "{r:?}"
                );
                expect(e, "21*2", "42");
            })
        }
    };
}
js!(
    distinct_symbols,
    "let a=Symbol('x'),b=Symbol('x'),w=new WeakSet([a]); [w.has(a),w.has(b),w.delete(a),w.has(a)].join()",
    "true,false,true,false"
);
js!(
    well_known_keys,
    "let m=new WeakMap([[Symbol.iterator,9]]);m.get(Symbol.iterator)",
    "9"
);
js!(
    map_delete,
    "let key=Symbol();let m=new WeakMap();m.set(key,1).set(key,2);[m.get(key),m.delete(key),m.has(key)].join()",
    "2,true,false"
);
js!(
    symbol_callback,
    "let key=Symbol();let m=new WeakMap();m.getOrInsertComputed(key,x=>x===key) && m.getOrInsert(key,9)",
    "true"
);
js!(
    ref_symbol,
    "let k=Symbol('r'); new WeakRef(k).deref()===k",
    "true"
);
js!(
    ordinary_object_keys,
    "let o={};let m=new WeakMap([[o,12]]);new WeakRef(o).deref()===o && m.get(o)===12",
    "true"
);
js!(
    global_symbol_lookup,
    "let s=Symbol.for('x'); [new WeakSet().has(s), new WeakMap().delete(s)].join()",
    "false,false"
);
error!(
    global_symbol_set,
    "new WeakSet([Symbol.for('x')])", "TypeError"
);
error!(
    global_symbol_map,
    "new WeakMap([[Symbol.for('x'), 1]])", "TypeError"
);
error!(
    global_symbol_ref,
    "new WeakRef(Symbol.for('x'))", "TypeError"
);
error!(weak_numbers, "new WeakMap().set(1,2)", "TypeError");
js!(
    dispose_function_return,
    "let log=[];function f(){using r={[Symbol.dispose](){log.push('d')}};return 42} [f(),...log].join()",
    "42,d"
);
js!(
    dispose_lifo,
    "let x='';let res=n=>({[Symbol.dispose](){x+=n}});{using a=res('a'),b=res('b');{using c=res('c')}} x",
    "cba"
);
js!(
    dispose_early_throw,
    "let x='';try {using a={[Symbol.dispose](){x+='d'}};throw 't'} catch(e){x+=e} x",
    "dt"
);
js!(
    dispose_partial,
    "let x='';try {using a={[Symbol.dispose](){x+='a'}},b={};}catch(e){x+=e.name}x",
    "aTypeError"
);
js!(
    dispose_cached_receiver,
    "let s=0;{using x={v:42,[Symbol.dispose](){s=this.v}};x[Symbol.dispose]=()=>{s=1}} s",
    "42"
);
js!(
    dispose_nullish,
    "(()=>{using a=null,b=undefined;return 42})()",
    "42"
);
js!(
    dispose_suppressed,
    "let out;try{using x={[Symbol.dispose](){throw 2}};throw 1}catch(e){out=[e.name,e.error,e.suppressed].join()}out",
    "SuppressedError,2,1"
);
js!(
    dispose_generator,
    "let x=0;function* f(){using r={[Symbol.dispose](){x++}};yield 1}const g=f();g.next();g.return();x",
    "1"
);
js!(
    dispose_iteration,
    "let x='';const item={[Symbol.dispose](){x+='d'}};for(using i of [item,item]){x+='b'}x",
    "bdbd"
);
js!(
    dispose_c_style_loop,
    "let x='';for(using i={[Symbol.dispose](){x+='d'}};x.length<2;){x+='b'}x",
    "bbd"
);
js!(
    dispose_break_continue,
    "let x='';for(let i=0;i<4;i++){using r={[Symbol.dispose](){x+=i}}; if(i===0)continue; if(i===2)break;}x",
    "012"
);
js!(
    dispose_async,
    "(async()=>{let x='';{await using a={async [Symbol.asyncDispose](){await 0;x+='a'}};using b={[Symbol.dispose](){x+='b'}}}return x})()",
    "ba"
);
js!(
    dispose_async_for,
    "(async()=>{let x='';const o={async [Symbol.asyncDispose](){await 0;x+='d'}};for(await using i of [o,o]){x+='b'}return x})()",
    "bdbd"
);
js!(
    dispose_async_fallback,
    "(async()=>{let x=0;{await using a={[Symbol.dispose](){x++}}}return x})()",
    "1"
);
js!(
    dispose_async_throw,
    "(async()=>{try{await using r={async [Symbol.asyncDispose](){throw 3}};throw 2}catch(e){return [e.name,e.error,e.suppressed].join()}})()",
    "SuppressedError,3,2"
);
error!(dispose_no_method, "{using r={}}", "TypeError");
error!(dispose_immutable, "(()=>{using r=null;r=2})()", "TypeError");
error!(dispose_invalid_loop, "for(using r in {}){}", "SyntaxError");
js!(
    inr,
    "(123456.50).toLocaleString('en-IN',{style:'currency',currency:'inr'})",
    "₹1,23,456.50"
);
js!(
    zero_decimal,
    "new Intl.NumberFormat('en-US',{style:'currency',currency:'JPY'}).format(11.8)",
    "¥12"
);
js!(
    three_decimals,
    "new Intl.NumberFormat('en',{style:'currency',currency:'KWD',currencyDisplay:'code'}).format(12)",
    "KWD\u{a0}12.000"
);
js!(
    accounting,
    "new Intl.NumberFormat('en-US',{style:'currency',currency:'USD',currencySign:'accounting'}).format(-1234.5)",
    "($1,234.50)"
);
js!(
    currency_parts,
    "let f=new Intl.NumberFormat('de',{style:'currency',currency:'EUR'}); f.formatToParts(1234.56).map(x=>x.value).join('')===f.format(1234.56)",
    "true"
);
error!(
    bad_currency,
    "new Intl.NumberFormat('en',{style:'currency',currency:'X'})", "RangeError"
);
js!(
    relative_auto,
    "new Intl.RelativeTimeFormat('en',{numeric:'auto'}).format(-1,'days')",
    "yesterday"
);
js!(
    relative_numeric_negative_zero,
    "new Intl.RelativeTimeFormat('en').format(-0,'day')",
    "0 days ago"
);
js!(
    relative_parts,
    "let f=new Intl.RelativeTimeFormat('de');f.formatToParts(1234.5,'hours').map(x=>x.value).join('')===f.format(1234.5,'hour')",
    "true"
);
error!(
    bad_relative,
    "new Intl.RelativeTimeFormat().format(NaN,'day')", "RangeError"
);
error!(
    bad_unit,
    "new Intl.RelativeTimeFormat().format(1,'century')", "RangeError"
);
js!(
    bengali_names,
    "new Intl.DisplayNames('bn',{type:'region'}).of('in')",
    "ভারত"
);
js!(
    script_names,
    "new Intl.DisplayNames('en',{type:'script'}).of('latn')",
    "Latin"
);
js!(
    calendar_names,
    "new Intl.DisplayNames('en',{type:'calendar'}).of('gregory')",
    "Gregorian Calendar"
);
js!(
    dialect_name,
    "new Intl.DisplayNames('en',{type:'language'}).of('en-GB')",
    "British English"
);
js!(
    currency_name,
    "new Intl.DisplayNames('en',{type:'currency'}).of('usd')",
    "US Dollar"
);
js!(
    name_fallback,
    "typeof new Intl.DisplayNames('en',{type:'region',fallback:'none'}).of('QQ')",
    "undefined"
);
error!(
    invalid_name,
    "new Intl.DisplayNames('en',{type:'region'}).of('USA')", "RangeError"
);
error!(
    invalid_receiver,
    "Intl.DurationFormat.prototype.format.call({}, {seconds:2})", "TypeError"
);
js!(
    duration_digital,
    "new Intl.DurationFormat('en',{style:'digital'}).format({hours:1, minutes:2,seconds:3,milliseconds:5})",
    "1:02:03.005"
);
js!(
    duration_fraction,
    "new Intl.DurationFormat('en',{style:'digital',fractionalDigits:2}).format({seconds:-3,milliseconds:-678})",
    "-0:00:03.67"
);
js!(
    duration_long,
    "new Intl.DurationFormat('en',{style:'long'}).format({hours:1,minutes:3})",
    "1 hour, 3 minutes"
);
js!(
    duration_parts,
    "let d=new Intl.DurationFormat('en',{style:'digital'}),v={days:1,minutes:2,seconds:8}; d.formatToParts(v).map(x=>x.value).join('')===d.format(v)",
    "true"
);
error!(
    bad_duration_sign,
    "new Intl.DurationFormat('en').format({hours:1,minutes:-2})", "RangeError"
);
error!(
    bad_duration_fraction,
    "new Intl.DurationFormat('en').format({seconds:1.5})", "RangeError"
);
error!(
    bad_duration_empty,
    "new Intl.DurationFormat('en').format({})", "TypeError"
);
js!(
    supported_locales,
    "Intl.RelativeTimeFormat.supportedLocalesOf(['de','en-IN','zz','bn','de']).join()",
    "de,en-IN,bn"
);
js!(
    service_tags,
    "Object.prototype.toString.call(new Intl.DurationFormat('en'))",
    "[object Intl.DurationFormat]"
);
#[test]
fn gc_keeps_live_symbol_keys() {
    run(|e| {
        expect(
            e,
            "let k=Symbol('k');let w=new WeakMap([[k,42]]);let r=new WeakRef(k);w.get(k)",
            "42",
        );
        e.collect_garbage();
        expect(e, "w.get(r.deref())", "42");
        expect(e, "k=null;42", "42");
        e.collect_garbage();
        expect(e, "typeof r.deref()", "undefined");
    })
}
#[test]
fn module_resources() {
    run(|e| {
        e.register(
            "./main.mjs",
            "await using x={async [Symbol.asyncDispose](){await 0;globalThis.finished=true}};",
        )
        .unwrap();
        let r = e.module("./main.mjs");
        assert!(r.passed(), "{r:?}");
        expect(e, "finished", "true");
    })
}
#[test]
fn repeat_after_exceptions() {
    run(|e| {
        expect(
            e,
            "let n=0; function round(){using a={[Symbol.dispose](){n++}};throw Error('expected')} 0",
            "0",
        );
        for i in 0..250 {
            assert!(!e.eval("round()").passed());
            expect(e, "Promise.resolve(n)", &(i + 1).to_string());
            if i % 25 == 0 {
                e.collect_garbage()
            }
        }
    })
}
#[test]
fn repeat_fresh_realms() {
    run(|_| {
        for _ in 0..50 {
            let mut e = Engine::for_page("https://example.invalid/", Limits::default()).unwrap();
            expect(
                &mut e,
                "let k=Symbol();let s=new WeakSet([k]);s.has(k)",
                "true",
            );
        }
    })
}
#[test]
fn original_language_cases() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_waypoint-js"))
        .arg("--compare")
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(out.status.success() && report["total"] == 163 && report["passed"] == 163);
    assert!(
        report["cases"]
            .as_array()
            .unwrap()
            .iter()
            .all(|case| case["pass"] == true)
    );
}
#[test]
fn locale_reference_cases() {
    run(|e| {
        let cases: Vec<[String; 4]> = serde_json::from_str(include_str!("locales.json")).unwrap();
        assert_eq!(cases.len(), 235);
        for [locale, kind, script, expected] in cases {
            let r = e.eval(&script);
            assert!(r.passed(), "{locale} {kind} {r:?}");
            assert_eq!(r.value, expected, "{locale} {kind}");
        }
    })
}
js!(
    registry_symbols,
    "let s=Symbol(),t=Symbol(),r=new FinalizationRegistry(()=>{});r.register(s,42,t);r.unregister(t)",
    "true"
);
error!(
    registry_registered,
    "new FinalizationRegistry(()=>{}).register(Symbol.for('x'),42)", "TypeError"
);
error!(
    registry_identical,
    "let s=Symbol();new FinalizationRegistry(()=>{}).register(s,s)", "TypeError"
);
js!(
    suppressed_constructor,
    "let e=SuppressedError(2,1,'both');[e instanceof Error,e instanceof SuppressedError,e.message,e.name,e.error,e.suppressed].join()",
    "true,true,both,SuppressedError,2,1"
);
js!(
    suppressed_throw,
    "let err;try{using r={[Symbol.dispose](){throw 2}};throw 1}catch(e){err=e}err instanceof SuppressedError && err instanceof Error",
    "true"
);
js!(
    dispose_async_adopt,
    "let a=new AsyncDisposableStack();let b=[];a.defer(async()=>{await 0;b.push('c')});a.adopt(7,n=>{b.push(n)});a.disposeAsync().then(()=>b.join())",
    "7,c"
);
js!(
    dispose_async_failures,
    "(async()=>{let a=[];try{await using stack=new AsyncDisposableStack();stack.defer(async()=>{a.push(1);throw 1});stack.defer(async()=>{a.push(2);throw 2})}catch(e){a.push(e.name,e.error,e.suppressed)}return a.join()})()",
    "2,1,SuppressedError,1,2"
);
js!(
    dispose_async_move,
    "(async()=>{let n=0,s=new AsyncDisposableStack();s.defer(()=>n++);let t=s.move(); await s.disposeAsync();await t.disposeAsync();await t.disposeAsync();return [s.disposed,t.disposed,n].join()})()",
    "true,true,1"
);
js!(
    dispose_async_preference,
    "(async()=>{let out=''; {await using s=new AsyncDisposableStack();s.use({[Symbol.dispose](){out+='s'},async [Symbol.asyncDispose](){await 0;out+='a'}})}return out})()",
    "a"
);
