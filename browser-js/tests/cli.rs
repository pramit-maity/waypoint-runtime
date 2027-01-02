use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
};
fn command() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_waypoint-js"));
    c.current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::null());
    c
}
fn output(args: &[&str], expected: i32) -> Output {
    let o = command().args(args).output().unwrap();
    assert_eq!(o.status.code(), Some(expected), "{o:?}");
    o
}
fn json(args: &[&str], expected: i32) -> Value {
    let o = output(args, expected);
    assert!(o.stderr.is_empty(), "{o:?}");
    serde_json::from_slice(&o.stdout).unwrap()
}
#[test]
fn offline_self_test() {
    assert!(output(&["--self-test"], 0).stdout.starts_with(b"PASS"));
}
#[test]
fn eval_and_messages() {
    let r = json(
        &[
            "--json",
            "--eval",
            "console.warn('careful'); Promise.resolve(6*7)",
        ],
        0,
    );
    assert_eq!(r["value"], "42");
    assert_eq!(r["console"][0]["level"], "warn");
}
#[test]
fn unicode_pipe() {
    let mut child = command()
        .arg("--json")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all("'কলকাতা'".as_bytes())
        .unwrap();
    let r = child.wait_with_output().unwrap();
    assert!(r.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&r.stdout).unwrap()["value"],
        "কলকাতা"
    );
}
#[test]
fn sample_classic() {
    let out = output(&["examples/hello.js"], 0);
    assert_eq!(
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        ["Squares 1, 4, 9, 16", "Microtask finished", "Total 30"]
    );
}
#[test]
fn module_graph_with_json() {
    let r = json(&["--json", "examples/modules/main.mjs"], 0);
    assert_eq!(r["console"][0]["text"], "Basket total 42");
    let url = r["console"][1]["text"].as_str().unwrap();
    assert!(
        url.starts_with("Loaded from file:///") && url.ends_with("/examples/modules/main.mjs"),
        "{url}"
    );
}
#[test]
fn syntax_only() {
    assert_eq!(
        json(
            &["--json", "--check", "--eval", "throw new Error('not run')"],
            0
        )["syntax"],
        "ok"
    );
    output(&["--check", "--eval", "function("], 1);
    output(
        &["--module", "--check", "--eval", "import './not-found.mjs'"],
        0,
    );
}
#[test]
fn timeout_exits_worker_process() {
    let r = json(
        &[
            "--json",
            "--timeout-ms",
            "100",
            "--eval",
            "function spin(){for(let i=0;i<4000000;i++){}} while(true) spin()",
        ],
        124,
    );
    assert!(r["errors"][0].as_str().unwrap().contains("timed out"));
}
#[test]
fn rejects_invalid_arguments() {
    output(&["--eval"], 1);
    output(&["--timeout-ms", "-1", "--eval", "42"], 1);
    output(&["--eval", "2", "examples/hello.js"], 1);
    output(&["--no-such-option"], 1);
}
#[test]
fn eval_operand_is_not_an_option() {
    let r = output(&["--eval", "--json"], 1);
    assert!(r.stdout.is_empty() && !r.stderr.is_empty());
}
#[test]
fn missing_file() {
    let r = json(&["--json", "examples/absent-script.js"], 1);
    assert_eq!(r["kind"], "error");
}
#[test]
fn rejection_visible_to_caller() {
    let r = json(&["--json", "--eval", "Promise.reject('failed')"], 1);
    assert!(r["errors"][0].as_str().unwrap().contains("failed"));
}
struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn local_module_boundaries() {
    let path = std::env::temp_dir().join(format!(
        "waypoint js {}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let fixture = Fixture(path);
    let folder = fixture.0.join("test with spaces");
    fs::create_dir(&folder).unwrap();
    let start = folder.join("entry.mjs");
    let outside = fixture.0.join("outside.js");
    fs::write(&outside, "console.log('escaped')").unwrap();
    fs::write(folder.join("bad.txt"), "console.log('escaped')").unwrap();
    let run = |source: &str, code| {
        fs::write(&start, source).unwrap();
        let o = output(&["--json", start.to_str().unwrap()], code);
        assert!(!String::from_utf8_lossy(&o.stdout).contains("escaped"));
    };
    run("import '../outside.js'", 1);
    run("import './%2e%2e/outside.js'", 1);
    run("import './bad.txt'", 1);
    run("import 'https://example.invalid/test.js'", 1);
    run("import './missing.mjs'", 1);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, folder.join("link.js")).unwrap();
        run("import './link.js'", 1);
    }
    fs::write(folder.join("ok.js"), "\u{feff}export default 42").unwrap();
    run(
        "import answer from './ok.js'; if(answer!==42) throw Error()",
        0,
    );
}
