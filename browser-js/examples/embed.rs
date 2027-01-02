//! Run with cargo run --locked --example embed. No HTTP connection is made.
use waypoint_js::{Engine, Limits};

fn main() -> Result<(), String> {
    let mut page = Engine::for_page("https://example.invalid/page/", Limits::default())?;
    page.register("./lib.js", "export const twice = n => n * 2")?;
    page.register(
        "./main.mjs",
        "import {twice} from './lib.js'; globalThis.compute = ({count}) => twice(count);",
    )?;
    let scripts = page.module("./main.mjs");
    if !scripts.passed() {
        return Err(scripts.errors.join("\n"));
    }
    let reply = page.call("compute", &[serde_json::json!({"count":21})]);
    if !reply.passed() || reply.value != "42" {
        return Err(format!("Unexpected reply {reply:?}"));
    }
    println!("Host received {}", reply.value);
    Ok(())
}
