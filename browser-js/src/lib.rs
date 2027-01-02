//! Component 10. Each JavaScript execution context owns its own globals and job queue.
#![forbid(unsafe_code)]
pub use boa_engine as boa;
mod bytes;
mod dispose;
mod engine;
mod host;
mod intl;
mod modules;
mod zip;
pub use engine::{Engine, Limits, MAX_SOURCE, Report, check};
pub use host::Message;
pub use modules::read_source;

/// Exercise the executable and library without any external resources.
pub fn self_test() -> Result<(), String> {
    let mut a = Engine::new()?;
    let r = a.eval(
        "globalThis.x=40; function sum(a,b){return a+b}
         console.log('sync');
         Promise.resolve().then(()=>console.log('promise'));
         queueMicrotask(()=>console.log('microtask'));
         Promise.resolve(x+2)",
    );
    if !r.passed()
        || r.value != "42"
        || r.console
            .iter()
            .map(|m| m.text.as_str())
            .collect::<Vec<_>>()
            != ["sync", "promise", "microtask"]
    {
        return Err(format!("Script or jobs failed • {r:?}"));
    }
    if a.call("sum", &[10.into(), 32.into()]).value != "42" {
        return Err("Host call failed".into());
    }
    a.register("./math.js", "export const answer = 42")?;
    a.register(
        "./main.mjs",
        "import {answer} from './math.js'; globalThis.result = await Promise.resolve(answer);",
    )?;
    let r = a.module("./main.mjs");
    if !r.passed() || a.eval("result").value != "42" {
        return Err(format!("Module failed • {r:?}"));
    }
    if a.eval("throw new Error('expected')").passed() || a.eval("x").value != "40" {
        return Err("Exception handling failed".into());
    }
    let extended = a.eval(r#"
        (() => {
            const key = Symbol();
            const keys = new WeakSet([key]);
            let closed = false;
            { using file = { [Symbol.dispose]() { closed = true } } }
            const money = new Intl.NumberFormat("en", { style: "currency", currency: "USD" });
            return closed && keys.has(key) && money.format(12) === "$12.00"
                && new Intl.RelativeTimeFormat("en").format(-1, "day") === "1 day ago"
                && new Intl.DisplayNames("en", { type: "region" }).of("IN") === "India"
                && new Intl.DurationFormat("en", { style: "digital" }).format({ minutes: 4 }) === "0:04:00";
        })()
    "#);
    if !extended.passed() || extended.value != "true" {
        return Err(format!("Extended checks failed • {extended:?}"));
    }
    let mut b = Engine::new()?;
    if b.eval("typeof x").value != "undefined" {
        return Err("Globals leaked".into());
    }
    Ok(())
}

/// Each fixture evaluates to a boolean. Report every outcome, including unsupported features.
pub fn compare() -> Result<bool, String> {
    let probes: Vec<(String, String, String)> =
        serde_json::from_str(include_str!("../tests/language.json")).map_err(|e| e.to_string())?;
    if probes.is_empty() {
        return Err("Missing fixtures".into());
    }
    let mut results = Vec::new();
    let mut passed = 0;
    for (section, name, code) in &probes {
        let mut engine = Engine::new()?;
        let r = engine.eval(code);
        let ok = r.passed() && r.value == "true" && r.kind == "boolean";
        passed += usize::from(ok);
        results.push(serde_json::json!({"section":section,"name":name,"pass":ok,"value":r.value,"errors":r.errors}));
    }
    println!(
        "{}",
        serde_json::json!({"engine":"Waypoint JS","total":probes.len(),"passed":passed,"cases":results})
    );
    Ok(passed == probes.len())
}
