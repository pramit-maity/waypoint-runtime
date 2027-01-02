# Waypoint JS v2 · Browser component 10

A standalone JavaScript console and Rust library for the browser project. This version leaves the other browser components unchanged.

The parser, bytecode interpreter, garbage collector and most standard objects come from the open-source [Boa 0.22.0](https://crates.io/crates/boa_engine/0.22.0) Rust engine. Waypoint provides a Rust host, URL-based module loading, task accounting, execution reports and additional built-ins. The JavaScript files are examples and test inputs. Running the Windows executable does not require Node.js, Python, a browser or an installed Rust toolchain.

**Use trusted test scripts only.** This preview has no process sandbox. It cannot safely run arbitrary downloaded website code. It does not create a window, fetch pages, or expose `window`, `document`, DOM events, `fetch`, timers, WebAssembly or Node.js APIs.

## What changed in 0.2.0

All six previously failing cases pass in the original 163-case suite. The package contains local Rust forks of Boa's AST, parser and engine, plus data extracted from Unicode CLDR 48.0.0. See [the change summary](CHANGES.md) and [test scope](verification/RESULTS.md). Keep the entire folder when building from source.

## Try it in Windows PowerShell

Extract the ZIP. Open the extracted `browser-js` folder in RSCode or File Explorer. Open PowerShell in the folder that contains `waypoint-js.exe` and run these commands.

```powershell
.\waypoint-js.exe --self-test
.\waypoint-js.exe --eval "6 * 7"
.\waypoint-js.exe .\examples\hello.js
.\waypoint-js.exe .\examples\modules\main.mjs
.\waypoint-js.exe .\examples\modern.js
```

The first command should print `PASS`. The expression should print `42`. The script logs the squares, a microtask message and `Total 30`. The module loads a JSON basket and a second module. It prints `Basket total 42` and its file URL. The last example uses all six repaired features and ends with `Cleaned up true`.

The included executable is an unsigned x86-64 Windows console build. It was cross-compiled on Linux. To check the file against the packaged digest, compare these two outputs.

```powershell
(Get-FileHash .\waypoint-js.exe -Algorithm SHA256).Hash
Get-Content .\verification\windows-sha256.txt
```

## Use the console

Run `.\waypoint-js.exe` with no arguments in a terminal. Each line is a complete script in the same context. For example, enter these lines individually.

```js
let price = 14
Promise.resolve(price * 3)
Uint8Array.fromHex("4869").toBase64()
```

The last two lines should give `42` and `SGk=`. Use `:reset` to start over, `:gc` to request garbage collection, `:help` for commands and `:quit` to exit. Use a file for multiline code.

## More commands

```powershell
.\waypoint-js.exe --json --eval "console.log('hi'); 40 + 2"
.\waypoint-js.exe --check .\examples\modules\main.mjs
.\waypoint-js.exe --module --eval "console.log(await Promise.resolve(42))"
.\waypoint-js.exe --timeout-ms 3000 .\examples\hello.js
$report = .\waypoint-js.exe --compare | ConvertFrom-Json
$report | Select-Object passed, total
$report.cases | Where-Object { -not $_.pass }
.\waypoint-js.exe --timeout-ms 30000 .\examples\stability.js
```

- A `.js` entry runs as a classic script. A `.mjs` entry uses ES module semantics. Use `--module` to force module mode. Piped input must be UTF-8.
- `--check` parses only the entry source. It does not resolve imports or execute the program.
- `--json` produces a structured report for script evaluation. The result value is display text, even for numbers. The `kind` field gives its type.
- `--self-test` is a quick host integration check. `--compare` runs all 163 included language probes and returns JSON. Expect **163 passed out of 163**, exit code **0**, and an empty list of failed cases. A failed probe still returns code 1. The stress example checks 10,000 cleanup operations. See [the verification report](verification/RESULTS.md).
- For normal execution, exit code 0 indicates completion, 1 indicates an error and 124 indicates the process deadline elapsed. A console session can continue after a normal script error.

## Build and test the source

Open this folder in RSCode and use its integrated PowerShell terminal with a current stable Rust toolchain and the Windows build tools for that toolchain. The first build downloads the locked dependencies from crates.io. The development build uses less disk space by disabling debug info and incremental output.

```powershell
cargo build --locked --release
cargo test --locked
cargo test --locked --release
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked --example embed
.\target\release\waypoint-js.exe --self-test
```

The newly built binary is under `target\release`. See [integration notes](INTEGRATION.md) for the library API and limits, [comparison details](verification/COMPARISON.md) for the individual results, and [third-party software](THIRD-PARTY.md) for sources and notices.
