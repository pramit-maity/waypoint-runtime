# Waypoint Runtime 0.3.0

Component 11 is a standalone Rust document and Web API runtime. It supplies a console application and an embeddable Rust library. The Windows x64 binary is unsigned and cross-compiled on Linux. See [verification results](verification/RESULTS.md) for tested configurations and limitations.

**Networking starts enabled.** Loading a page can send real requests, including POST requests made by scripts. Use trusted test pages and scripts. The sandbox is experimental. It has not been independently audited. Avoid using this build for sensitive logins or unrestricted browsing.

## Start on Windows 11

Extract the whole archive into a new folder. In RSCode, open the extracted `browser-runtime` folder. Open a PowerShell terminal in the folder that contains the executable.

```powershell
.\waypoint-runtime.exe --version
.\waypoint-runtime.exe --sandbox-test
.\waypoint-runtime.exe --demo
```

The first command should report version 0.3.0. The Windows policy check should print `PASS renderer sandbox windows-job-restricted-thread`. If sandbox initialization fails, the command stops. The demo should end with `Waypoint · Complete`.

### Open a web document

```powershell
.\waypoint-runtime.exe --open https://example.org/ --no-scripts --eval "document.title"
```

This downloads a page and prints the title. To run the site's scripts, omit `--no-scripts` on a trusted page. The application processes the DOM and displays text in the console. A graphical window, live layout and painting require the other browser components. Public websites were outside the verification environment.

### Try a worker and a shadow root offline

```powershell
.\waypoint-runtime.exe .\examples\offline.html --offline --url https://shop.example/ --run-scripts --resource "/worker.js=.\examples\worker.js" --json
```

The supplied script installs a worker and caches a JSON result. It posts a message to the page. A shadow root contains a named slot and an output element. The expected title is `Tea ₹20`. The report contains `"network":false`.

### Run the checks

```powershell
.\waypoint-runtime.exe --self-test
.\waypoint-runtime.exe --compare | ConvertFrom-Json | Select-Object passed,total
.\waypoint-runtime.exe --verify | ConvertFrom-Json | Select-Object passed,total,firefox_matches,chromium_matches
.\waypoint-runtime.exe --check-v3 | ConvertFrom-Json | Select-Object passed,total
```

The three groups contain 132, 132 and 43 cases. The last two start temporary servers on the loopback interface. The tests use recorded reference values. They do not launch installed browsers. The original difference between Chromium and Firefox concerns a synthetic mouse button value.

### Other controls

- `--url` sets the origin of local content. `--open` loads a URL. Local input scripts remain inert unless `--run-scripts` is present.
- `--offline` disables live exchanges for the page and its worker. Local resources, data URLs, and the in-memory cache remain usable.
- `--resource /path=filename` registers a text response. `--click "#id"` activates an element. `--advance-ms 500` advances the virtual clock. `--out snapshot.html` creates a new file and refuses to overwrite an existing one.
- Snapshots serialize light DOM markup. Scripts and links in the result can run or load when opened in another browser. Shadow trees, live property values and worker state are excluded.
- Use `--help` for the complete CLI syntax. The older `--allow-network` remains valid with an explicit address and is unnecessary in v3.

## Build and reproduce the tests

Rust 1.100.1 was used for verification. The first build requires registry access unless all the locked crates are already cached.

```powershell
cargo build --release --locked
cargo test --locked
cargo test --locked --release
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked --example embed
cargo run --locked --example reference
```

The final command starts a loopback test site. Open its printed URL in a fresh browser profile to run all reference cases. It uses temporary local test data, a cookie, Cache Storage and a service worker. Press Ctrl+C to stop the server.

See the [integration and limitations guide](INTEGRATION.md), [individual comparisons](verification/COMPARISON.md) and [dependency notices](THIRD-PARTY.md).
