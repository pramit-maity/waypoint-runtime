# JavaScript comparison

Each row uses the same expression from [the original fixtures](../tests/language.json). The two v2 runs and both executions of each reference engine produced the same results. See the [test method and limitations](RESULTS.md).

## By area

| Area | Waypoint v1 | Waypoint v2 | V8 | SpiderMonkey | JavaScriptCore |
|---|---:|---:|---:|---:|---:|
| Syntax | 12 / 12 | 12 / 12 | 12 / 12 | 12 / 12 | 12 / 12 |
| Scopes and objects | 14 / 14 | 14 / 14 | 14 / 14 | 14 / 14 | 14 / 14 |
| Classes and reflection | 13 / 13 | 13 / 13 | 13 / 13 | 13 / 13 | 13 / 13 |
| Numbers and math | 12 / 12 | 12 / 12 | 11 / 12 | 12 / 12 | 12 / 12 |
| Arrays | 15 / 15 | 15 / 15 | 15 / 15 | 15 / 15 | 15 / 15 |
| Collections | 14 / 15 | 15 / 15 | 13 / 15 | 15 / 15 | 15 / 15 |
| Text and Unicode | 12 / 12 | 12 / 12 | 12 / 12 | 12 / 12 | 12 / 12 |
| Regular expressions | 13 / 13 | 13 / 13 | 13 / 13 | 13 / 13 | 13 / 13 |
| Binary data | 12 / 12 | 12 / 12 | 10 / 12 | 12 / 12 | 12 / 12 |
| Iterators and generators | 10 / 10 | 10 / 10 | 9 / 10 | 10 / 10 | 9 / 10 |
| Asynchronous and errors | 11 / 12 | 12 / 12 | 12 / 12 | 12 / 12 | 10 / 12 |
| Dates and JSON | 11 / 11 | 11 / 11 | 8 / 11 | 11 / 11 | 11 / 11 |
| Internationalization | 8 / 12 | 12 / 12 | 12 / 12 | 12 / 12 | 12 / 12 |
| Total | 157 / 163 | 163 / 163 | 154 / 163 | 163 / 163 | 160 / 163 |

## Individual cases

| Area | Case | Waypoint v1 | Waypoint v2 | V8 | SpiderMonkey | JavaScriptCore |
|---|---|---|---|---|---|---|
| Syntax | Destructuring | Pass | Pass | Pass | Pass | Pass |
| Syntax | Template literals | Pass | Pass | Pass | Pass | Pass |
| Syntax | Tagged templates | Pass | Pass | Pass | Pass | Pass |
| Syntax | Optional chaining | Pass | Pass | Pass | Pass | Pass |
| Syntax | Nullish coalescing | Pass | Pass | Pass | Pass | Pass |
| Syntax | Logical assignment | Pass | Pass | Pass | Pass | Pass |
| Syntax | Rest and spread | Pass | Pass | Pass | Pass | Pass |
| Syntax | Numeric separators | Pass | Pass | Pass | Pass | Pass |
| Syntax | For of | Pass | Pass | Pass | Pass | Pass |
| Syntax | Optional catch binding | Pass | Pass | Pass | Pass | Pass |
| Syntax | Unicode identifiers | Pass | Pass | Pass | Pass | Pass |
| Syntax | Named recursion | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Closures | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Block scopes | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Temporal dead zone | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Arrow lexical this | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Strict this | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Default parameters | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Computed properties | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Prototype inheritance | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Property descriptors | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Object freeze | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Object entries | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Object own | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Object spread | Pass | Pass | Pass | Pass | Pass |
| Scopes and objects | Null prototype | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Public fields | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Private fields | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Private brand | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Static block | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Inheritance | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Private method | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Get and set | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | New target | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Proxy get | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Revocable proxy | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Reflect construct | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Reflect keys | Pass | Pass | Pass | Pass | Pass |
| Classes and reflection | Reflect apply | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | Safe integer | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | Negative zero | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | NaN | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | Integer multiply | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | Leading zero bits | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | Exponent precedence | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | BigInt shifts | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | BigInt truncation | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | Mixed BigInt throws | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | Decimal parsing | Pass | Pass | Pass | Pass | Pass |
| Numbers and math | Precise sum | Pass | Pass | **Fail** | Pass | Pass |
| Numbers and math | Float16 rounding | Pass | Pass | Pass | Pass | Pass |
| Arrays | Sparse holes | Pass | Pass | Pass | Pass | Pass |
| Arrays | Stable sort | Pass | Pass | Pass | Pass | Pass |
| Arrays | Map reduce | Pass | Pass | Pass | Pass | Pass |
| Arrays | Flat map | Pass | Pass | Pass | Pass | Pass |
| Arrays | Flat depth | Pass | Pass | Pass | Pass | Pass |
| Arrays | Negative indexing | Pass | Pass | Pass | Pass | Pass |
| Arrays | Find last | Pass | Pass | Pass | Pass | Pass |
| Arrays | Find last index | Pass | Pass | Pass | Pass | Pass |
| Arrays | Immutable sort | Pass | Pass | Pass | Pass | Pass |
| Arrays | Immutable reverse | Pass | Pass | Pass | Pass | Pass |
| Arrays | Immutable splice | Pass | Pass | Pass | Pass | Pass |
| Arrays | Immutable replace | Pass | Pass | Pass | Pass | Pass |
| Arrays | Array from iterable | Pass | Pass | Pass | Pass | Pass |
| Arrays | Array from async | Pass | Pass | Pass | Pass | Pass |
| Arrays | Grouping | Pass | Pass | Pass | Pass | Pass |
| Collections | Map identity | Pass | Pass | Pass | Pass | Pass |
| Collections | Map groupBy | Pass | Pass | Pass | Pass | Pass |
| Collections | Map insert | Pass | Pass | **Fail** | Pass | Pass |
| Collections | Map insert computed | Pass | Pass | **Fail** | Pass | Pass |
| Collections | Set NaN | Pass | Pass | Pass | Pass | Pass |
| Collections | Set union | Pass | Pass | Pass | Pass | Pass |
| Collections | Set intersect | Pass | Pass | Pass | Pass | Pass |
| Collections | Set difference | Pass | Pass | Pass | Pass | Pass |
| Collections | Set symmetric difference | Pass | Pass | Pass | Pass | Pass |
| Collections | Subset check | Pass | Pass | Pass | Pass | Pass |
| Collections | Weak key | Pass | Pass | Pass | Pass | Pass |
| Collections | Weak symbols | **Fail** | Pass | Pass | Pass | Pass |
| Collections | Weak reference | Pass | Pass | Pass | Pass | Pass |
| Collections | Finalization registry | Pass | Pass | Pass | Pass | Pass |
| Collections | Symbol registry | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Code points | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Surrogate pair iteration | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Canonical normalization | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | String raw | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Padding | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Replace all | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Malformed surrogate | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Repair surrogate | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Trim unicode | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Unicode case | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Locale case | Pass | Pass | Pass | Pass | Pass |
| Text and Unicode | Negative string index | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Named captures | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Positive lookbehind | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Negative lookbehind | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Unicode property | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Bengali letters | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Dot all | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Sticky | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Match indices | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Match all | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Unicode sets | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Named backreference | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Escape literal | Pass | Pass | Pass | Pass | Pass |
| Regular expressions | Inline modifiers | Pass | Pass | Pass | Pass | Pass |
| Binary data | Typed bytes | Pass | Pass | Pass | Pass | Pass |
| Binary data | Signed integers | Pass | Pass | Pass | Pass | Pass |
| Binary data | Big integer arrays | Pass | Pass | Pass | Pass | Pass |
| Binary data | Typed array copy | Pass | Pass | Pass | Pass | Pass |
| Binary data | DataView endian | Pass | Pass | Pass | Pass | Pass |
| Binary data | DataView float16 | Pass | Pass | Pass | Pass | Pass |
| Binary data | Float16 array | Pass | Pass | Pass | Pass | Pass |
| Binary data | Resizable buffers | Pass | Pass | Pass | Pass | Pass |
| Binary data | ArrayBuffer transfer | Pass | Pass | Pass | Pass | Pass |
| Binary data | Hex decoding | Pass | Pass | **Fail** | Pass | Pass |
| Binary data | Base64 encoding | Pass | Pass | **Fail** | Pass | Pass |
| Binary data | Atomics add | Pass | Pass | Pass | Pass | Pass |
| Iterators and generators | Generator yield | Pass | Pass | Pass | Pass | Pass |
| Iterators and generators | Iterator return | Pass | Pass | Pass | Pass | Pass |
| Iterators and generators | Custom iterator | Pass | Pass | Pass | Pass | Pass |
| Iterators and generators | Iterator map | Pass | Pass | Pass | Pass | Pass |
| Iterators and generators | Iterator take | Pass | Pass | Pass | Pass | Pass |
| Iterators and generators | Iterator drop | Pass | Pass | Pass | Pass | Pass |
| Iterators and generators | Iterator flat map | Pass | Pass | Pass | Pass | Pass |
| Iterators and generators | Iterator reduce | Pass | Pass | Pass | Pass | Pass |
| Iterators and generators | Iterator zip | Pass | Pass | **Fail** | Pass | **Fail** |
| Iterators and generators | Async generator | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Async functions | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Promise aggregation | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | All settled | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Any promise | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Promise finally | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Promise resolvers | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Promise try | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Aggregate error | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Error cause | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Error predicate | Pass | Pass | Pass | Pass | Pass |
| Asynchronous and errors | Explicit resource management | **Fail** | Pass | Pass | Pass | **Fail** |
| Asynchronous and errors | Disposable stack | Pass | Pass | Pass | Pass | **Fail** |
| Dates and JSON | UTC round trip | Pass | Pass | Pass | Pass | Pass |
| Dates and JSON | Calendar overflow | Pass | Pass | Pass | Pass | Pass |
| Dates and JSON | Invalid dates | Pass | Pass | Pass | Pass | Pass |
| Dates and JSON | Temporal leap year | Pass | Pass | **Fail** | Pass | Pass |
| Dates and JSON | Temporal instant | Pass | Pass | **Fail** | Pass | Pass |
| Dates and JSON | Temporal timezone | Pass | Pass | **Fail** | Pass | Pass |
| Dates and JSON | JSON reviver | Pass | Pass | Pass | Pass | Pass |
| Dates and JSON | JSON replacer | Pass | Pass | Pass | Pass | Pass |
| Dates and JSON | JSON source context | Pass | Pass | Pass | Pass | Pass |
| Dates and JSON | Raw JSON | Pass | Pass | Pass | Pass | Pass |
| Dates and JSON | Encoded URI | Pass | Pass | Pass | Pass | Pass |
| Internationalization | Indian numbering | Pass | Pass | Pass | Pass | Pass |
| Internationalization | Currency formatting | **Fail** | Pass | Pass | Pass | Pass |
| Internationalization | Date formatting | Pass | Pass | Pass | Pass | Pass |
| Internationalization | Plural rules | Pass | Pass | Pass | Pass | Pass |
| Internationalization | List formatting | Pass | Pass | Pass | Pass | Pass |
| Internationalization | Collation | Pass | Pass | Pass | Pass | Pass |
| Internationalization | Grapheme segmentation | Pass | Pass | Pass | Pass | Pass |
| Internationalization | Locale canonicalization | Pass | Pass | Pass | Pass | Pass |
| Internationalization | Locale parsing | Pass | Pass | Pass | Pass | Pass |
| Internationalization | Relative time | **Fail** | Pass | Pass | Pass | Pass |
| Internationalization | Display names | **Fail** | Pass | Pass | Pass | Pass |
| Internationalization | Duration formatting | **Fail** | Pass | Pass | Pass | Pass |
