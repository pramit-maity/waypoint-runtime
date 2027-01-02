#![forbid(unsafe_code)]
use std::{
    env,
    io::{self, BufRead, IsTerminal, Read, Write},
    path::Path,
    process::{self, ExitCode},
    sync::mpsc,
    thread,
    time::Duration,
};
use waypoint_js::{Engine, Limits, MAX_SOURCE, Report, check, read_source};

const HELP: &str = r#"Waypoint JS 0.7.0  |  Browser component 10
waypoint-js                          Interactive console or piped UTF-8 source
waypoint-js --eval "6 * 7"           Evaluate an expression or script
waypoint-js program.js               Run a local classic script
waypoint-js main.mjs                 Run a local ES module and its imports
waypoint-js --module program.js      Force module mode
waypoint-js --check main.mjs         Parse only
waypoint-js --json --eval "1 + 2"    Print the execution report as JSON
waypoint-js --timeout-ms 3000 file.js
waypoint-js --self-test              Check core integration offline
waypoint-js --compare                Run the included language probes

Use trusted test code. This preview has no OS sandbox or browser DOM.
File mode permits imports of JS and JSON in the entry directory and its subfolders.
Interactive commands are :help, :reset, :gc, :quit. One input line is one script."#;

fn terminal_text(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() && !matches!(c, '\n' | '\t') {
                '�'
            } else {
                c
            }
        })
        .collect()
}
fn show(r: &Report, json: bool) {
    if json {
        println!("{}", serde_json::to_string(r).expect("serializable report"));
        return;
    }
    for line in &r.console {
        if line.level == "log" {
            println!("{}", terminal_text(&line.text));
        } else {
            println!("[{}] {}", line.level, terminal_text(&line.text));
        }
    }
    if r.dropped_messages > 0 {
        eprintln!("{} more console messages suppressed", r.dropped_messages);
    }
    for error in &r.errors {
        eprintln!("{}", terminal_text(error));
    }
    if r.passed() && r.kind != "undefined" {
        println!("{}", terminal_text(&r.value));
    }
}

// Hard CLI backstop. Rust hosts should run untrusted inputs out of process.
fn timed<T>(ms: u64, json: bool, f: impl FnOnce() -> T) -> Result<T, String> {
    let (done, stop) = mpsc::channel();
    let guard = thread::Builder::new()
        .name("execution deadline".into())
        .spawn(move || {
            if let Err(mpsc::RecvTimeoutError::Timeout) =
                stop.recv_timeout(Duration::from_millis(ms))
            {
                show(
                    &Report::failure(format!("Execution timed out after {ms} ms")),
                    json,
                );
                let _ = io::stdout().flush();
                process::exit(124);
            }
        })
        .map_err(|e| e.to_string())?;
    let result = f();
    let _ = done.send(());
    guard.join().map_err(|_| "Deadline thread failed")?;
    Ok(result)
}
fn console(ms: u64) -> Result<bool, String> {
    let mut engine = Engine::new()?;
    println!("Waypoint JS 0.7.0    |    Rust + Boa    |    :help for commands");
    println!("Try [1, 2, 3].map(n => n * n)   or   Promise.resolve(42)");
    let mut input = io::stdin().lock();
    loop {
        print!("js> ");
        io::stdout().flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        if input
            .by_ref()
            .take(MAX_SOURCE as u64 + 1)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?
            == 0
        {
            break;
        }
        if line.len() > MAX_SOURCE {
            return Err("Input exceeds the source limit".into());
        }
        match line.trim() {
            "" => continue,
            ":quit" | ":exit" => break,
            ":reset" => {
                engine = Engine::new()?;
                println!("Fresh context");
            }
            ":help" => println!("{HELP}"),
            ":gc" => {
                engine.collect_garbage();
                println!("Garbage collection complete");
            }
            _ => show(&timed(ms, false, || engine.eval(&line))?, false),
        }
    }
    Ok(true)
}
fn run(args: &[String], json: bool) -> Result<bool, String> {
    let (mut module, mut parse, mut ms) = (false, false, 10_000);
    let (mut text, mut file) = (None, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(true);
            }
            "--version" => {
                println!("Waypoint JS {} (Boa 0.22.0)", env!("CARGO_PKG_VERSION"));
                return Ok(true);
            }
            "--self-test" => {
                timed(ms, json, waypoint_js::self_test)??;
                println!(
                    "PASS scripts, promises, microtasks, modules, host calls, errors, isolation, weak symbols, disposal and Intl"
                );
                return Ok(true);
            }
            "--compare" => return timed(90_000, json, waypoint_js::compare)?,
            "--json" => (),
            "--module" => module = true,
            "--check" => parse = true,
            "--timeout-ms" => {
                ms = args
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .filter(|n| (10..=120000).contains(n))
                    .ok_or("Choose 10 to 120000 ms")?;
            }
            "-e" | "--eval" if text.is_none() && file.is_none() => {
                text = Some(args.next().ok_or("Missing --eval source")?.clone())
            }
            s if !s.starts_with('-') && text.is_none() && file.is_none() => {
                file = Some(Path::new(s))
            }
            _ => return Err("Unknown or conflicting arguments. See --help".into()),
        }
    }
    let source = if let Some(p) = file {
        module |= p.extension().is_some_and(|s| s == "mjs");
        read_source(p)?
    } else if let Some(code) = text {
        code
    } else if io::stdin().is_terminal() {
        if json || parse || module {
            return Err("Supply a script file, --eval code or piped input".into());
        }
        return console(ms);
    } else {
        let mut s = String::new();
        io::stdin()
            .take(MAX_SOURCE as u64 + 1)
            .read_to_string(&mut s)
            .map_err(|e| e.to_string())?;
        s
    };
    if source.len() > MAX_SOURCE {
        return Err("Source exceeds 4 MiB".into());
    }
    if parse {
        timed(ms, json, || check(&source, module))??;
        println!(
            "{}",
            if json {
                r#"{"syntax":"ok"}"#
            } else {
                "Syntax OK"
            }
        );
        return Ok(true);
    }
    let report = timed(ms, json, || -> Result<Report, String> {
        let mut e = if let Some(p) = file {
            Engine::for_file(p, Limits::default())?
        } else {
            Engine::new()?
        };
        if module {
            let entry = e.base().as_str().to_owned();
            e.register(&entry, &source)?;
            Ok(e.module(&entry))
        } else {
            Ok(e.eval(&source))
        }
    })??;
    show(&report, json);
    Ok(report.passed())
}
fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut options = args.iter();
    let mut json = false;
    while let Some(arg) = options.next() {
        match arg.as_str() {
            "--eval" | "-e" | "--timeout-ms" => {
                options.next();
            }
            "--json" => json = true,
            _ => (),
        }
    }
    let worker = thread::Builder::new()
        .name("Waypoint JS".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(move || run(&args, json));
    match worker.map(|t| t.join()) {
        Ok(Ok(Ok(true))) => ExitCode::SUCCESS,
        Ok(Ok(Ok(false))) => ExitCode::FAILURE,
        Ok(Ok(Err(e))) => {
            show(&Report::failure(e), json);
            ExitCode::FAILURE
        }
        _ => {
            show(
                &Report::failure("JavaScript worker stopped unexpectedly"),
                json,
            );
            ExitCode::FAILURE
        }
    }
}
