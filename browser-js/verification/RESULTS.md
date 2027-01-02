# Waypoint JS v2 verification

27 December 2026 · Rust 1.100.1 · Modified Boa 0.22.0 · Linux x86-64

## Results

| Check | Debug, one test thread | Optimized, four test threads |
|---|---:|---:|
| Original CLI tests | 12 / 12 | 12 / 12 |
| Original runtime tests | 60 / 60 | 60 / 60 |
| New regression tests | 72 / 72 | 72 / 72 |
| Total Rust tests | 144 / 144 | 144 / 144 |
| Original language suite | 163 / 163 | 163 / 163 |
| Locale outputs matching V8 | 235 / 235 | 235 / 235 |
| Stress example | Pass | Pass |
| Formatting, Clippy with warnings denied, self-test and embedding example | Pass | Pass |

Two Rust tests run the language and locale suites. The rows overlap and should not be added together. Both runs executed the package tests with no ignored cases. Upstream dependency test suites were outside this run.

The [original v1 run](baseline.json) reproduced all six failures. Version 2 passed each of them. The [fixture digests](original-inputs.txt) were checked against the original archive. The comparison command returned exit code 0. No expected failures or skipped tests were added.

| Fixed case | Additional checks |
|---|---|
| Weak symbols | Map and set identity, WeakRef, registry tokens, registered symbol rejection |
| Automatic cleanup | Early exits, nested exceptions, partial initialization, generators, loops and async disposal |
| Currency | INR grouping, yen, three-place decimals, negative values, accounting and parts |
| Relative time | Plurals, negative zero, automatic labels, invalid units and parts |
| Display names | Indian region names, languages, scripts, currencies, calendars and fallback |
| Duration | Digital and long formats, fractional seconds, mixed signs, invalid inputs and parts |

## Comparisons

The [per-case matrix](COMPARISON.md) uses 163 small expressions from [the unchanged input file](../tests/language.json). Success requires the boolean value true. Waypoint ran each case in a new engine and checked for execution errors. The three reference engines ran the expressions in order through global eval in one realm per run. The V8 host was Node 24.24.0, SpiderMonkey ran in a headless Firefox ESR page over loopback, and the third host was the JavaScriptCoreGTK library.

For locale comparisons, each of 47 locales received five calls covering negative USD formatting, past relative time, the name of India, long duration and a digital clock with fractional seconds. The [expected values](../tests/locales.json) came from V8 with ICU 78.3. Two independent executions against that host compared the complete text, including Unicode direction marks. See the [debug results](pass-1/locale-comparison.json) and [optimized results](pass-2/locale-comparison.json).

Each [stress run](../examples/stability.js) checked 10,000 cleanups, 1,000 handled exceptions, 100 promise resumptions and the final sum. Additional tests repeated failures and recovery 250 times and created 50 fresh realms. A separate Rust project imported this package by path and ran the embedding example.

## Evidence and limitations

The [debug](pass-1/tests.txt) and [optimized](pass-2/tests.txt) logs include all test names. Both directories also contain lint, smoke, stress and reference-engine output. Absolute build directories in logs have been shortened.

The Windows x64 executable and the [Windows test binaries](windows-test-build.txt) were cross-compiled for x86_64-pc-windows-gnu. Only the executable ships. Its PE architecture, [imports](windows-imports.txt) and [SHA-256](windows-sha256.txt) were checked.

These are targeted tests. They do not cover the full Test262 suite or Web Platform Tests, long-running browser sessions, security isolation, rendering or performance parity. See the [implementation notes](../CHANGES.md) for known limits. Only run scripts you trust.
