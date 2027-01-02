![Waypoint JavaScript engine · component 10 · 0.7.0 · Script source → Boa execution → Value or error](media/route.svg)

[Waypoint Browser](https://github.com/pramit-maity/waypoint-browser)  ·  [Where this fits](https://github.com/pramit-maity/waypoint-browser/tree/0.8.0/components/browser-js)  ·  [Source](src/engine.rs)  ·  [Why Rust](#why-rust)  ·  [Try it](#try-it)  ·  [Contribute](CONTRIBUTING.md)  ·  [License](LICENSE)

# JavaScript engine

**[Release 0.7.0](https://github.com/pramit-maity/waypoint-js/releases/tag/0.7.0)** · [Windows setup](https://github.com/pramit-maity/waypoint-js/releases/download/0.7.0/waypoint-js-0.7.0-Setup-x64.exe) · [Linux package](https://github.com/pramit-maity/waypoint-js/releases/download/0.7.0/waypoint-js-0.7.0-amd64.deb) · [Source](https://github.com/pramit-maity/waypoint-js/releases/download/0.7.0/waypoint-js-0.7.0-source.zip)

Compatibility rebuild for the media-enabled runtime. This release updates package and console version information and retains the 0.6.0 JavaScript engine behavior.

**Evaluate JavaScript and resolve modules.** The console can evaluate a snippet without opening a window. In Waypoint, the browser runtime adds the document and network APIs. The language engine uses Boa for parsing, bytecode execution, garbage collection and standard objects.

## Why Rust

**How can a script engine report more than a return value?**

Waypoint embeds [Boa](THIRD-PARTY.md) and implements the surrounding host in Rust. The [engine](src/engine.rs) groups the context, loader and job queue together. It packages the result, console output, errors and job count in a `Report`.

The host configures iteration, recursion and job budgets through `Limits`. Its [module loader](src/modules.rs) can resolve test modules without opening a browser window.

### Why it matters

A regression test can check both the value a script returned and the work it scheduled. Hard deadlines still need a separate process, and Boa uses garbage collection for JavaScript objects.

## Try it

From this repository’s root, use Rust 1.100.1 with Cargo and the platform build tools. The first build needs registry access.

```sh
cargo run --locked --bin waypoint-js -- --eval "6 * 7"
```

The expression evaluates to 42. Next, run `cargo run --locked --bin waypoint-js -- examples/hello.js` to see the file entry point.

Run the library tests with `cargo test --locked --lib`.

## Limits in 0.7.0

The standalone console has no browser sandbox. Only run trusted examples. The console alone provides no live page DOM, and an engine test cannot establish compatibility with a complete website.

## Read the code

Start with [`src/engine.rs`](src/engine.rs) and [`src/modules.rs`](src/modules.rs). The [original component guide](COMPONENT.md) preserves earlier examples and verification notes. Its references to bundled executables and previous version numbers describe the earlier distribution. This repository contains source.

## Contributing

Contributions are welcome. Add a trusted script that schedules a promise reaction. Assert the output order and report any difference between script and module execution.

[Contribution guide](CONTRIBUTING.md) · [Report an issue](https://github.com/pramit-maity/waypoint-js/issues) · [License](LICENSE)

**[Waypoint Community License 1.0](LICENSE)** · You can build, modify, contribute and share original Waypoint code for free with credit. Identify your changes and keep the license. Selling copies or including them in a paid product requires separate written permission. You may only claim authorship of your own work. This is a source-available license. Separate licenses continue to govern third-party material.

See this component in the [Waypoint 0.8.0 source tree](https://github.com/pramit-maity/waypoint-browser/tree/0.8.0/components/browser-js).

[← Desktop shell](https://github.com/pramit-maity/waypoint-shell)  ·  [All twelve components](https://github.com/pramit-maity/waypoint-browser#components)  ·  [Web runtime →](https://github.com/pramit-maity/waypoint-runtime)
