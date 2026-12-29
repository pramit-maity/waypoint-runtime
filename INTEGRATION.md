# Using the document runtime

## Trust boundaries

The command-line application separates the host and renderer. The host reads the requested local files, downloads a requested document, checks network policy and writes an optional snapshot. A child receives the HTML and approved text resources over pipes, executes page code and returns a structured report. The host fixes the page origin. A renderer cannot request an arbitrary file path through this protocol.

| Platform | Enforced when normal CLI page execution starts | Remaining limitations |
|---|---|---|
| Linux x86-64 and AArch64 | A seccomp system-call allowlist with thread synchronization, no new privileges, parent-death signal, CPU, address-space and file-size limits. New file opens, direct sockets, process creation and executable mappings are outside the allowlist. | The x86-64 policy was exercised locally. AArch64 has no runtime test here. No independent escape assessment, namespace separation or site-per-process architecture. |
| Windows x64 | A Job Object with process, memory, CPU and UI limits. A restricted impersonation token is applied to the worker thread. The application sends network operations through the host pipes. | Cross-compiled only. This is a weaker boundary than the Linux filter. It does not implement AppContainer or a kernel-enforced network prohibition. A compromised native process could have more access than the script thread. |
| Other platforms | The CLI stops if policy setup is unavailable. | No portable isolation fallback. |

The parent and child use a 30-second process deadline. The broker accepts at most 513 frames, each at most 40 MiB. The built-in test suites are trusted local code and run in the host. Ordinary page runs including the demo and sandbox test use the child. Treat all inputs as trusted during development. The application has no mature browser-wide security model, CSP enforcement or production site isolation.

## Rust host integration

Add the local dependency to your application.

```toml
[dependencies]
waypoint-runtime = { path = "../browser-runtime" }
```

See [the embedding example](examples/embed.rs). The library runs in the caller's process. Use the CLI worker architecture for process separation. Direct calls to `Runtime::new` do not install an OS sandbox.

1. Create one Runtime per document with an absolute HTTP or HTTPS address and decoded HTML. Use a worker thread with adequate stack space. The CLI uses 32 MiB.
2. Networking is enabled at construction. Call `set_network_enabled(false)` before any evaluation to force offline operation. For a custom broker, install an HTTP callback with `set_transport` and then configure sockets using `set_socket_transport`. Setting a custom HTTP transport clears the direct WebSocket transport.
3. Use `register_resource` for approved responses and `register_module` for module text. Registered GET and HEAD resources take priority over an ordinary network request. A controlling worker can intercept requests first.
4. Call `start` once to execute scripts and dispatch readiness events. Use `eval` for deliberate host evaluation and `click` for an interaction. Call `advance` with elapsed virtual milliseconds and a task limit. Read the returned errors, console, remaining tasks and dropped message count.
5. Read `title()` or `html()`. Supply the light DOM snapshot separately to your parser and rendering pipeline. Drop the Runtime at navigation. The included Waypoint JS source is a local dependency. Other browser components remain independent.

## Shadow DOM

Open and closed imperative roots use separate document fragments in the shared arena. The runtime supports scoped queries, named and default slots, assigned nodes and elements, flattened fallback content, slotchange, composed root lookup, focus retargeting and event-path filtering. Basic embedded style rules are resolved per tree. Outside observers do not see mutations inside the root.

Declarative shadow templates, manual slot assignment, full delegatesFocus behavior, custom element lifecycle, adopted stylesheets, all shadow CSS selectors and a composed-tree rendering bridge remain incomplete. A closed shadow root is an API visibility feature. Do not rely on it for security isolation.

## Workers and Cache Storage

On HTTPS and loopback origins the page exposes a service-worker container. A classic script is checked for origin, path, MIME type, redirects and permitted scope. It runs in a separate JavaScript context with no page DOM. Installation and activation wait for registered promises. A worker can claim the page, intercept fetches, answer with a Response, fall back to the network or use the shared cache. Basic JSON messages support worker replies. Worker event processing is bounded to 256 tasks and 1,000 virtual milliseconds per event.

Each session retains at most one active registration. Entries and registrations live in memory and expire with the Runtime. The cache supports up to 32 names, 128 entries and 16 MiB total. It supports same-origin GET entries. Persistent browser profiles, several concurrent registrations, automatic worker version checks, full Vary semantics, background sync, push, module workers, navigation interception and complete client management remain open.

## Network behavior

- The broker uses reqwest, rustls, WebPKI roots and the experimental RustCrypto provider. HTTP/1.1 and HTTP/2, gzip, Brotli and deflate decoding, redirects, preflight, filtered CORS responses and an in-memory host-only cookie jar are included. A maximum of 20 redirects is followed. Mixed-content checks and host/address filtering apply on each hop. Cookie support is limited to same-origin sessions. Third-party cookie storage, Domain attributes and persistent cookies are excluded.
- Explicit loopback pages can communicate with the same loopback host. General private and reserved destination ranges are restricted. Cross-origin reads require CORS. Requests using no-cors return opaque responses for cross-origin targets. Host policy is deliberately narrower than a desktop browser for some redirects and addresses.
- Responses are buffered before JavaScript receives them. Body readers return chunks up to 16 KiB. Request and decoded response bodies have a 4 MiB limit. HTTP work can block the event pump for up to the configured timeout. Abort before dispatch is supported. In-flight cancellation, live network backpressure, unrestricted streaming and progressive XHR delivery remain incomplete.
- Request, Response, Headers, URLSearchParams, text FormData and asynchronous XMLHttpRequest are available. The host can load the initial document, classic scripts and nested JavaScript modules. The HTML parser runs before script execution. Cross-origin scripts require CORS. The program does not automatically download all CSS, media and image subresources.
- WebSockets support brokered text, ArrayBuffer messages, selected subprotocols and close events. Delivery polls on virtual ticks and needs continued calls to advance. There is an eight-connection limit per broker. Secure sockets use the Rust TLS stack. Only plain loopback WebSocket exchanges were run here. Blob messages, arbitrary long sessions and browser cookie integration are incomplete.
- HTTP/3 and QUIC, WebTransport, WebRTC, full HTTP caching and revalidation, authentication prompts, proxies, complete EventSource, file uploads, full navigation lifecycle and production compatibility with arbitrary sites remain unverified or unimplemented.

## Test materials

The local TLS unit tests use a disposable loopback certificate, public test key and private test issuer certificate in tests/support. Never install them as trusted system credentials or reuse them in a deployment. The client loads that issuer only in a test build. Registry access is needed for a first uncached Cargo build. The bundled browser test page uses JavaScript as input to compare actual browser behavior.
