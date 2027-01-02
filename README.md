![Waypoint Web runtime · component 11 · 0.7.0 · Page + scripts → Events and tasks → DOM snapshot](media/route.svg)

[Waypoint Browser](https://github.com/pramit-maity/waypoint-browser)  ·  [Where this fits](https://github.com/pramit-maity/waypoint-browser/tree/0.8.0/components/browser-runtime)  ·  [Source](src/events.rs)  ·  [Why Rust](#why-rust)  ·  [Try it](#try-it)  ·  [Contribute](CONTRIBUTING.md)  ·  [License](LICENSE)

# Web runtime

**[Release 0.7.0](https://github.com/pramit-maity/waypoint-runtime/releases/tag/0.7.0)** · [Windows setup](https://github.com/pramit-maity/waypoint-runtime/releases/download/0.7.0/waypoint-runtime-0.7.0-Setup-x64.exe) · [Linux package](https://github.com/pramit-maity/waypoint-runtime/releases/download/0.7.0/waypoint-runtime-0.7.0-amd64.deb) · [Source](https://github.com/pramit-maity/waypoint-runtime/releases/download/0.7.0/waypoint-runtime-0.7.0-source.zip)

The document model now recognizes media elements and reports supported media types. Media decoding and playback run in separate Waypoint components.

**Connect scripts to documents and web APIs.** A button click can change a document title. The host passes eligible events to a restricted renderer. Its runtime applies the changes and returns a snapshot so the window can display the new title without restarting the script.

## Why Rust

**How does a click become a new page title?**

The runtime dispatches an event, runs the eligible script and returns a document update. [The broker protocol](src/sandbox.rs) represents fetches, socket operations and completion as variants of one Rust enum. The host matches each incoming message to its handler.

Adding a new variant makes the compiler flag exhaustive matches that need another case. The protocol also checks message length, while [the task queue](src/tasks.rs) controls when scheduled work runs.

### Why it matters

The browser can apply an updated title and markup without rerunning the entire page script. The message types also make it easier to review what a renderer may ask the broker to do.

## Try it

This repository includes the matching JavaScript dependency under `browser-js`. Run `cargo run --locked -- --self-test` from the root, or use the full browser checkout below.

The runtime uses the sibling JavaScript crate and its patched Boa engine. Use the [main checkout](https://github.com/pramit-maity/waypoint-browser/tree/main) so Cargo can resolve those paths. Run these commands from a short parent directory in Developer PowerShell after installing the [build tools](https://github.com/pramit-maity/waypoint-browser/blob/main/BUILD.md#source-build).

```powershell
git clone --branch 0.8.0 --depth 1 https://github.com/pramit-maity/waypoint-browser.git
cd waypoint-browser
cargo run --locked --manifest-path components/browser-runtime/Cargo.toml -- --demo
```

To try your edits, work in `components/browser-runtime` inside that checkout.

Run from the main checkout. Follow the document changes in the demo and compare the event handlers in `examples/demo.html` with the dispatcher in `src/events.rs`.

Run the library tests with `cargo test --locked --manifest-path components/browser-runtime/Cargo.toml --lib`.

## Limits in 0.7.0

Networking starts enabled. Use only trusted test pages. Timer updates are bounded and click dispatch covers a limited set of targets. Detected content security policies can disable scripts. Shadow DOM and service worker experiments remain partial, and the sandbox has no independent audit.

## Read the code

Start with [`src/events.rs`](src/events.rs) and [`src/sandbox.rs`](src/sandbox.rs). The [original component guide](COMPONENT.md) preserves earlier examples and verification notes. Its references to bundled executables and previous version numbers describe the earlier distribution. This repository contains source.

## Contributing

Contributions are welcome. Add a local page with one button that changes the title twice. Record the two expected snapshots and test the event order without sending network requests.

[Contribution guide](CONTRIBUTING.md) · [Report an issue](https://github.com/pramit-maity/waypoint-runtime/issues) · [License](LICENSE)

**[Waypoint Community License 1.0](LICENSE)** · You can build, modify, contribute and share original Waypoint code for free with credit. Identify your changes and keep the license. Selling copies or including them in a paid product requires separate written permission. You may only claim authorship of your own work. This is a source-available license. Separate licenses continue to govern third-party material.

See this component in the [Waypoint 0.8.0 source tree](https://github.com/pramit-maity/waypoint-browser/tree/0.8.0/components/browser-runtime).

[← JavaScript engine](https://github.com/pramit-maity/waypoint-js)  ·  [All twelve components](https://github.com/pramit-maity/waypoint-browser#components)  ·  [Profile storage →](https://github.com/pramit-maity/waypoint-storage)
