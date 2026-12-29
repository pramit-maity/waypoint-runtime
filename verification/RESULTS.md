# Component 11 verification

Two checks on Linux x86-64 used Rust 1.100.1 with Cargo.lock. Pass 1 used the debug build with a single test thread. Pass 2 used the optimized build with three test threads. Each directory contains the raw JSON results, console examples, formatting and lint logs, and the Rust test log.

| Check | Pass 1 | Pass 2 |
|---|---:|---:|
| Rust tests including integration tests | 45/45 | 45/45 |
| Original probes | 132/132 | 132/132 |
| Extended and follow-up probes | 132/132 | 132/132 |
| Additional probes | 43/43 | 43/43 |
| Results matching Firefox 153.5.1 ESR | 307/307 | 307/307 |
| Results matching Chromium 156.0.8078.79 | 306/307 | 306/307 |
| Formatting and Clippy with warnings denied | Pass | Pass |
| Renderer policy self-test and offline demo | Pass | Pass |

The Rust tests also call the probe suites. The counts overlap. This is a selected regression suite and cannot estimate whole-browser compatibility or security. No public website compatibility rate was measured.

## Comparison method

The reference site in examples/reference.rs served tests/browser.html and the fixtures over loopback. Chromium and Firefox ran the same 307 cases twice. The CLI checks use stored expectations. We also compared every runtime result to each freshly captured browser result in order, checking the area, name and returned value or error. The two sets of five JSON files agree across runs. See [individual results](COMPARISON.md).

The first 264 tests use the unchanged cases.json, extended.json, followup.json, fixture.html and prelude.js from the previous archive. See inputs.txt for their SHA-256 digests. The additional cases cover Shadow DOM (18), network APIs (16), Cache Storage and workers (8), and a JavaScript syntax regression (1). All 43 agreed with both browsers. For case 231, a synthetic mouse event, the button value was 1 in Waypoint and Firefox and 0 in Chromium.

## Execution checks and limits

- Normal CLI page execution used a Linux child process. The renderer policy test checked file opening and direct socket creation. Brokered requests were tested with the default network setting and with the offline override. A dedicated test closed the original server before requesting a cached response through the worker.
- Local endpoints exercised HTTP/1.1, TLS with HTTP/2 negotiation and certificate rejection, CORS, redirects, compressed data, script and nested module loads, plus plain WebSocket text and binary echo. The environment did not permit general public-site verification. Secure WebSockets and long-running sessions were not tested.
- Windows x64 release and test targets cross-compiled with the GNU toolchain. See windows-test-build.txt, windows-imports.txt and windows-sha256.txt. Wine failed at startup before an application result. There was no native Windows run. No Windows policy pass is claimed.
- Read [the integration guide](../INTEGRATION.md) before use. The sandbox and RustCrypto TLS backend are experimental. Keep testing to trusted pages. In-process library embedding provides no automatic OS sandbox.

## Reproduction

From the package root with Rust installed and the locked crates available, run the following commands. The offline flag on Cargo controls dependency downloads only.

```text
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline -- --test-threads=1
cargo test --locked --offline --release -- --test-threads=3
cargo run --locked --offline --release -- --sandbox-test
cargo run --locked --offline --release -- --compare
cargo run --locked --offline --release -- --verify
cargo run --locked --offline --release -- --check-v3
cargo run --locked --offline --example reference
```

For a fresh comparison, open the last command's local URL in a clean profile of each browser and compare the case results with the CLI JSON. The API checks use test pages and do not compare rendered pixels.
