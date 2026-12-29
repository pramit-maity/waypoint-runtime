![Waypoint Web runtime · component 11 · 0.5.0 · Page + scripts → Events and tasks → DOM snapshot](media/route.svg)

[Waypoint Browser](https://github.com/pramit-maity/waypoint-browser)  ·  [Where this fits](https://github.com/pramit-maity/waypoint-browser/tree/v0.5.0/components/browser-runtime)  ·  [Source](src/events.rs)  ·  [Try it](#try-it)

# Web runtime

**Connect scripts to documents and web APIs.** A button click can change a document title. The host passes eligible events to a restricted renderer. Its runtime applies the changes and returns a snapshot so the window can display the new title without restarting the script.

## Try it

The runtime uses the sibling JavaScript crate and its patched Boa engine. Use the [main checkout](https://github.com/pramit-maity/waypoint-browser/tree/v0.5.0) so Cargo can resolve those paths. Run these commands from a short parent directory in Developer PowerShell after installing the [build tools](https://github.com/pramit-maity/waypoint-browser/blob/v0.5.0/BUILD.md#source-build).

```powershell
git clone --branch v0.5.0 --depth 1 https://github.com/pramit-maity/waypoint-browser.git
cd waypoint-browser
cargo run --locked --manifest-path components/browser-runtime/Cargo.toml -- --demo
```

To try your edits, work in `components/browser-runtime` inside that checkout.

Run from the main checkout. Follow the document changes in the demo and compare the event handlers in `examples/demo.html` with the dispatcher in `src/events.rs`.

Run the library tests with `cargo test --locked --manifest-path components/browser-runtime/Cargo.toml --lib`.

## Why Rust here

Rust isolates the host and renderer interfaces in separate modules. Typed messages make the boundaries between event dispatch, network requests and document updates easier to check.

## Limits in 0.5.0

Networking starts enabled. Use only trusted test pages. Timer updates are bounded and click dispatch covers a limited set of targets. Detected content security policies can disable scripts. Shadow DOM and service worker experiments remain partial, and the sandbox has no independent audit.

## Read the code

Start with [`src/events.rs`](src/events.rs) and [`src/sandbox.rs`](src/sandbox.rs). The [original component guide](COMPONENT.md) preserves earlier examples and verification notes. Its references to bundled executables and previous version numbers describe the earlier distribution. This repository contains source.

**AI-assisted development** · Waypoint used AI assistance for implementation, integration and documentation. This component is the `v0.5.0` snapshot of the matching folder in the browser repository.

[← JavaScript engine](https://github.com/pramit-maity/waypoint-js)  ·  [All twelve components](https://github.com/pramit-maity/waypoint-browser#components)  ·  [Profile storage →](https://github.com/pramit-maity/waypoint-storage)
