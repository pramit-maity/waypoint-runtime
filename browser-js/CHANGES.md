# Waypoint JS 0.2.0

The project remains an independent Rust library and command-line application. The JS files in examples, tests and the vendored upstream benchmarks are inputs. Runtime changes are written in Rust. The Windows GNU build links the normal platform runtime and system libraries.

## Weak symbol keys

Unregistered symbols and well-known symbols work in the tested WeakSet, WeakMap, WeakRef and FinalizationRegistry operations. The VM gives each eligible symbol a per-context identity object and uses Boa's existing weak collection machinery. A dynamic identity tracks the symbol's reference-counted allocation through a weak reference. Symbol.for keys are rejected on insertion. The runtime releases temporary roots at a job checkpoint and prunes dead identities.

The new tests check symbol identity, registered symbols, ordinary objects, deletion, callback arguments, weak reference behavior across collections, and finalization registration tokens. They do not prove collection of every graph containing cycles. A map value that holds its own symbol key can prolong its lifetime. Finalizer timing and memory retention under extended browsing remain unverified.

## Resource management

The parser and scope analyzer track immutable resource declarations, including loop heads. The compiler emits a protected region per resource scope and three internal VM operations for registration, cleanup and error combination. A callback is captured when a resource is registered. Cleanup proceeds in reverse order. The VM awaits async callbacks, restores the previous completion when appropriate and retains successive failures as SuppressedError objects. The host supplies DisposableStack, AsyncDisposableStack and SuppressedError.

The original failure was a block with a using declaration that did not run cleanup on exit. Additional tests cover function returns, throws, loop control, generator closure, nested blocks, modules, async fallback, invalid resources and manual disposal. Rare parser contexts and scheduling interactions still need wider conformance testing.

## Internationalization

The implementation uses ICU4X through Boa and includes selected Unicode CLDR 48 tables for 47 locales. It adds currency decoration and fraction defaults to NumberFormat, including parts, locale-sensitive symbols and accounting formats. It also supplies RelativeTimeFormat, DisplayNames and DurationFormat with native Rust constructors, options and prototype methods.

The comparison covers five outputs per bundled locale. Locale fallback, uncommon currencies, pluralized currency names, numbering systems, non-finite numbers, precision extremes and all combinations of duration options have not been validated exhaustively. An unsupported locale can use fallback data.

## Packaging

The modified Boa crates are bundled as local path dependencies. No changes to earlier browser components are required. Version 1 of the language fixtures, command-line tests and runtime tests is preserved byte for byte. See [verification](verification/RESULTS.md) for the new tests and the exact scope of the results.
