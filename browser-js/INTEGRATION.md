# Integrating the Rust library

The crate exposes `waypoint_js` to a Rust host. Keep one `Engine` per document in its owning thread. A fresh instance has an independent global environment and module cache. Drop it on navigation. A compartment inside one process does not isolate hostile content from that process.

## Local embedding example

Run `cargo run --locked --example embed` to execute [the complete example](examples/embed.rs). The example uses an in-memory module graph and a Rust-to-JavaScript function call. It prints `Host received 42`. The example domain is a URL base only. No network request occurs.

To use the crate from a sibling project later, add a path dependency in that project's Cargo.toml.

```toml
[dependencies]
waypoint-js = { path = "../browser-js" }
serde_json = "1"
```

All three modified Boa crates use relative path dependencies inside this package. Keep the `vendor` folder in place. The standalone project and the embedding project use the same patched parser, AST and interpreter without workspace overrides. Build a fresh engine on a thread with sufficient stack space, as in the CLI.

## Execution model

| API | Behaviour |
|---|---|
| `Engine::new()` | Fresh globals and jobs using an internal HTTPS base |
| `Engine::for_page(url, limits)` | An HTTP or HTTPS base for resolving preloaded sources. Credentials are rejected |
| `Engine::for_file(path, limits)` | Opt in to the development file loader, rooted at the entry file's canonical parent |
| `register(specifier, source)` | Register a module once at its URL, relative to the engine base or absolute |
| `eval(source)` and `eval_at(url, source)` | Execute a classic script with the corresponding URL for dynamic imports |
| `module(specifier)` | Load, link and evaluate a module graph, with a cache per resolved URL |
| `call(name, args)` | Invoke a global callable with JSON arguments. This avoids inserting data into script text |
| `check(source, as_module)` | Syntax check in a fresh context |
| `context()` | Mutable access to Boa for future native bindings. Only trusted Rust host code should use this |
| `collect_garbage()` | Request a collection on the current thread |

`eval`, `eval_at`, `call` and `module` drain queued jobs and return a `Report`. Check `passed()` or `errors` first. Other fields give the display value, type, captured console entries, dropped message count and number of enqueued jobs. A fulfilled promise is unwrapped for display. A promise still awaiting external work can have kind `pending`. Pending top-level await is an error after the queue drains. Unhandled rejections and thrown microtasks are reported. A logged `console.error` does not throw an exception.

## Module and browser boundaries

Use page mode for browser integration. The host must fetch and validate scripts, enforce origin policy, CORS, CSP, integrity and MIME requirements, resolve redirects and import maps, and schedule classic, deferred, async and module scripts. Register needed modules before evaluation, including dynamic dependencies. The library never requests a missing module over HTTP. Use relative URL paths such as `./math.mjs` or absolute URLs. Bare package names are unsupported. JSON imports need a `.json` URL and `with { type: "json" }`.

The local file loader accepts regular `.js`, `.mjs` and `.json` imports beneath the canonical entry directory. Keep the directory trusted and stable while running. The loader uses filesystem checks and does not provide OS-level confinement. Do not use this loader for internet pages.

The engine runs script and promise jobs. A browser host must provide the DOM and web APIs, navigation, timers, external task processing, and invalidation for layout and painting. Keep those concerns separate from the current library. No earlier project is linked to this package.

## Default budgets

| Resource | Default |
|---|---|
| UTF-8 source | 4 MiB per input |
| Registered or loaded module sources | 128 URLs and 16 MiB combined |
| Loop and recursion guards | 5,000,000 loop iterations and recursion setting 256 |
| Jobs accepted per evaluation | 20,000 |
| Individual JS buffer allocation hook | 64 MiB |
| Console | 512 messages and 64 KiB of text per evaluation |
| CLI deadline | 10 seconds per evaluation, configurable from 10 to 120,000 ms. The comparison suite has a 90 second deadline |

The CLI runs its engine on a worker thread with a 32 MiB stack. Its watchdog terminates the entire CLI on timeout. The library has no hard wall-clock deadline, aggregate heap cap or process sandbox. Before handling untrusted pages, isolate scripts in a restricted process with memory, CPU and time limits and a carefully defined host interface. Discard an engine after a resource limit is hit if a clean state is required. A failed script may already have changed its globals.
