# Third-party software

This index covers the Rust dependency trees for the Linux test build and Windows release. The lists include build tools. Cargo.lock records the exact dependency versions and registry checksums.

See notices/crates.txt for packaged license and attribution files. For Boa family crates with no bundled text file, the declared Unlicense option is used and its text is included. Rust standard library and Windows toolchain notices are in the same directory.

### Local changes and locale data

`vendor/boa_ast`, `vendor/boa_parser` and `vendor/boa_engine` are modified copies of the 0.22.0 crates listed below, distributed under their Unlicense option. The [change summary](CHANGES.md) lists the modifications. The original crate manifests are retained as Cargo.toml.orig. The root Cargo.lock records the local path dependencies and the remaining registry checksums.

The files in `vendor/boa_engine/src/builtins/intl/locale_data` include derived Unicode CLDR 48.0.0 data from [CLDR JSON](https://github.com/unicode-org/cldr-json). The source packages are cldr-core, cldr-numbers-full, cldr-localenames-full, cldr-dates-full and cldr-units-full. See the [Unicode license](notices/CLDR.txt). These are bundled data files. The runtime does not require an npm installation.

| Package | Declared license options |
|---|---|
| [aligned-vec 0.6.4](https://crates.io/crates/aligned-vec/0.6.4) | MIT |
| [allocator-api2 0.2.22](https://crates.io/crates/allocator-api2/0.2.22) | MIT OR Apache-2.0 |
| [arrayvec 0.7.9](https://crates.io/crates/arrayvec/0.7.9) | MIT OR Apache-2.0 |
| [async-channel 2.5.0](https://crates.io/crates/async-channel/2.5.0) | Apache-2.0 OR MIT |
| [autocfg 1.5.2](https://crates.io/crates/autocfg/1.5.2) | Apache-2.0 OR MIT |
| [base64 0.22.1](https://crates.io/crates/base64/0.22.1) | MIT OR Apache-2.0 |
| [bitflags 2.13.2](https://crates.io/crates/bitflags/2.13.2) | MIT OR Apache-2.0 |
| [boa_ast 0.22.0](https://crates.io/crates/boa_ast/0.22.0) | Unlicense OR MIT |
| [boa_engine 0.22.0](https://crates.io/crates/boa_engine/0.22.0) | Unlicense OR MIT |
| [boa_gc 0.22.0](https://crates.io/crates/boa_gc/0.22.0) | Unlicense OR MIT |
| [boa_icu_provider 0.22.0](https://crates.io/crates/boa_icu_provider/0.22.0) | Unlicense OR MIT |
| [boa_interner 0.22.0](https://crates.io/crates/boa_interner/0.22.0) | Unlicense OR MIT |
| [boa_macros 0.22.0](https://crates.io/crates/boa_macros/0.22.0) | Unlicense OR MIT |
| [boa_parser 0.22.0](https://crates.io/crates/boa_parser/0.22.0) | Unlicense OR MIT |
| [boa_string 0.22.0](https://crates.io/crates/boa_string/0.22.0) | Unlicense OR MIT |
| [bytemuck 1.25.2](https://crates.io/crates/bytemuck/1.25.2) | Zlib OR Apache-2.0 OR MIT |
| [bytemuck_derive 1.12.1](https://crates.io/crates/bytemuck_derive/1.12.1) | Zlib OR Apache-2.0 OR MIT |
| [calendrical_calculations 0.2.4](https://crates.io/crates/calendrical_calculations/0.2.4) | Apache-2.0 |
| [cfg-if 1.0.5](https://crates.io/crates/cfg-if/1.0.5) | MIT OR Apache-2.0 |
| [chacha20 0.10.2](https://crates.io/crates/chacha20/0.10.2) | MIT OR Apache-2.0 |
| [cobs 0.3.0](https://crates.io/crates/cobs/0.3.0) | MIT OR Apache-2.0 |
| [concurrent-queue 2.5.0](https://crates.io/crates/concurrent-queue/2.5.0) | Apache-2.0 OR MIT |
| [core_maths 0.1.1](https://crates.io/crates/core_maths/0.1.1) | MIT |
| [cow-utils 0.1.3](https://crates.io/crates/cow-utils/0.1.3) | MIT |
| [cpufeatures 0.3.2](https://crates.io/crates/cpufeatures/0.3.2) | MIT OR Apache-2.0 |
| [critical-section 1.2.0](https://crates.io/crates/critical-section/1.2.0) | MIT OR Apache-2.0 |
| [crossbeam-utils 0.8.23](https://crates.io/crates/crossbeam-utils/0.8.23) | MIT OR Apache-2.0 |
| [dashmap 6.2.1](https://crates.io/crates/dashmap/6.2.1) | MIT |
| [databake 0.2.1](https://crates.io/crates/databake/0.2.1) | Unicode-3.0 |
| [databake-derive 0.2.2](https://crates.io/crates/databake-derive/0.2.2) | Unicode-3.0 |
| [deranged 0.5.9](https://crates.io/crates/deranged/0.5.9) | MIT OR Apache-2.0 |
| [displaydoc 0.2.7](https://crates.io/crates/displaydoc/0.2.7) | MIT OR Apache-2.0 |
| [dynify 0.1.2](https://crates.io/crates/dynify/0.1.2) | MIT OR Apache-2.0 |
| [dynify-macros 0.1.2](https://crates.io/crates/dynify-macros/0.1.2) | MIT OR Apache-2.0 |
| [either 1.19.0](https://crates.io/crates/either/1.19.0) | MIT OR Apache-2.0 |
| [equator 0.4.2](https://crates.io/crates/equator/0.4.2) | MIT |
| [equator-macro 0.4.2](https://crates.io/crates/equator-macro/0.4.2) | MIT |
| [equivalent 1.0.3](https://crates.io/crates/equivalent/1.0.3) | Apache-2.0 OR MIT |
| [erased-serde 0.4.12](https://crates.io/crates/erased-serde/0.4.12) | MIT OR Apache-2.0 |
| [event-listener 5.4.2](https://crates.io/crates/event-listener/5.4.2) | Apache-2.0 OR MIT |
| [event-listener-strategy 0.5.4](https://crates.io/crates/event-listener-strategy/0.5.4) | Apache-2.0 OR MIT |
| [fast-float2 0.2.4](https://crates.io/crates/fast-float2/0.2.4) | MIT OR Apache-2.0 |
| [fastrand 2.5.0](https://crates.io/crates/fastrand/2.5.0) | Apache-2.0 OR MIT |
| [fixed_decimal 0.7.3](https://crates.io/crates/fixed_decimal/0.7.3) | Unicode-3.0 |
| [fixedbitset 0.5.9](https://crates.io/crates/fixedbitset/0.5.9) | MIT OR Apache-2.0 |
| [float16 0.1.7](https://crates.io/crates/float16/0.1.7) | MIT OR Apache-2.0 |
| [foldhash 0.2.0](https://crates.io/crates/foldhash/0.2.0) | Zlib |
| [form_urlencoded 1.2.3](https://crates.io/crates/form_urlencoded/1.2.3) | MIT OR Apache-2.0 |
| [futures-concurrency 7.7.1](https://crates.io/crates/futures-concurrency/7.7.1) | MIT OR Apache-2.0 |
| [futures-core 0.3.34](https://crates.io/crates/futures-core/0.3.34) | MIT OR Apache-2.0 |
| [futures-io 0.3.34](https://crates.io/crates/futures-io/0.3.34) | MIT OR Apache-2.0 |
| [futures-lite 2.7.0](https://crates.io/crates/futures-lite/2.7.0) | Apache-2.0 OR MIT |
| [getrandom 0.4.4](https://crates.io/crates/getrandom/0.4.4) | MIT OR Apache-2.0 |
| [hashbrown 0.14.5](https://crates.io/crates/hashbrown/0.14.5) | MIT OR Apache-2.0 |
| [hashbrown 0.17.2](https://crates.io/crates/hashbrown/0.17.2) | MIT OR Apache-2.0 |
| [heck 0.5.0](https://crates.io/crates/heck/0.5.0) | MIT OR Apache-2.0 |
| [iana-time-zone 0.1.65](https://crates.io/crates/iana-time-zone/0.1.65) | MIT OR Apache-2.0 |
| [icu_calendar 2.3.0](https://crates.io/crates/icu_calendar/2.3.0) | Unicode-3.0 |
| [icu_calendar_data 2.3.0](https://crates.io/crates/icu_calendar_data/2.3.0) | Unicode-3.0 |
| [icu_casemap 2.3.0](https://crates.io/crates/icu_casemap/2.3.0) | Unicode-3.0 |
| [icu_collator 2.3.1](https://crates.io/crates/icu_collator/2.3.1) | Unicode-3.0 |
| [icu_collections 2.3.0](https://crates.io/crates/icu_collections/2.3.0) | Unicode-3.0 |
| [icu_datetime 2.3.0](https://crates.io/crates/icu_datetime/2.3.0) | Unicode-3.0 |
| [icu_decimal 2.3.0](https://crates.io/crates/icu_decimal/2.3.0) | Unicode-3.0 |
| [icu_list 2.3.0](https://crates.io/crates/icu_list/2.3.0) | Unicode-3.0 |
| [icu_locale 2.3.1](https://crates.io/crates/icu_locale/2.3.1) | Unicode-3.0 |
| [icu_locale_core 2.4.0](https://crates.io/crates/icu_locale_core/2.4.0) | Unicode-3.0 |
| [icu_locale_fallback 2.3.0](https://crates.io/crates/icu_locale_fallback/2.3.0) | Unicode-3.0 |
| [icu_locale_fallback_data 2.3.0](https://crates.io/crates/icu_locale_fallback_data/2.3.0) | Unicode-3.0 |
| [icu_normalizer 2.3.0](https://crates.io/crates/icu_normalizer/2.3.0) | Unicode-3.0 |
| [icu_normalizer_data 2.3.0](https://crates.io/crates/icu_normalizer_data/2.3.0) | Unicode-3.0 |
| [icu_pattern 0.5.1](https://crates.io/crates/icu_pattern/0.5.1) | Unicode-3.0 |
| [icu_plurals 2.3.0](https://crates.io/crates/icu_plurals/2.3.0) | Unicode-3.0 |
| [icu_properties 2.3.0](https://crates.io/crates/icu_properties/2.3.0) | Unicode-3.0 |
| [icu_properties_data 2.3.0](https://crates.io/crates/icu_properties_data/2.3.0) | Unicode-3.0 |
| [icu_provider 2.4.0](https://crates.io/crates/icu_provider/2.4.0) | Unicode-3.0 |
| [icu_provider_adapters 2.3.0](https://crates.io/crates/icu_provider_adapters/2.3.0) | Unicode-3.0 |
| [icu_provider_blob 2.3.0](https://crates.io/crates/icu_provider_blob/2.3.0) | Unicode-3.0 |
| [icu_segmenter 2.3.0](https://crates.io/crates/icu_segmenter/2.3.0) | Unicode-3.0 |
| [icu_time 2.3.0](https://crates.io/crates/icu_time/2.3.0) | Unicode-3.0 |
| [idna 1.1.0](https://crates.io/crates/idna/1.1.0) | MIT OR Apache-2.0 |
| [idna_adapter 1.2.2](https://crates.io/crates/idna_adapter/1.2.2) | Apache-2.0 OR MIT |
| [indexmap 2.15.0](https://crates.io/crates/indexmap/2.15.0) | Apache-2.0 OR MIT |
| [intrusive-collections 0.10.3](https://crates.io/crates/intrusive-collections/0.10.3) | MIT OR Apache-2.0 |
| [itertools 0.15.0](https://crates.io/crates/itertools/0.15.0) | MIT OR Apache-2.0 |
| [itoa 1.0.19](https://crates.io/crates/itoa/1.0.19) | MIT OR Apache-2.0 |
| [ixdtf 0.6.7](https://crates.io/crates/ixdtf/0.6.7) | Unicode-3.0 |
| [libc 0.2.192](https://crates.io/crates/libc/0.2.192) | MIT OR Apache-2.0 |
| [libm 0.2.16](https://crates.io/crates/libm/0.2.16) | MIT |
| [litemap 0.8.3](https://crates.io/crates/litemap/0.8.3) | Unicode-3.0 |
| [lock_api 0.4.14](https://crates.io/crates/lock_api/0.4.14) | MIT OR Apache-2.0 |
| [memchr 2.8.4](https://crates.io/crates/memchr/2.8.4) | Unlicense OR MIT |
| [num-bigint 0.5.1](https://crates.io/crates/num-bigint/0.5.1) | MIT OR Apache-2.0 |
| [num-conv 0.2.2](https://crates.io/crates/num-conv/0.2.2) | MIT OR Apache-2.0 |
| [num-integer 0.1.47](https://crates.io/crates/num-integer/0.1.47) | MIT OR Apache-2.0 |
| [num-traits 0.2.19](https://crates.io/crates/num-traits/0.2.19) | MIT OR Apache-2.0 |
| [num_enum 0.7.6](https://crates.io/crates/num_enum/0.7.6) | BSD-3-Clause OR MIT OR Apache-2.0 |
| [num_enum_derive 0.7.6](https://crates.io/crates/num_enum_derive/0.7.6) | BSD-3-Clause OR MIT OR Apache-2.0 |
| [num_threads 0.1.8](https://crates.io/crates/num_threads/0.1.8) | MIT OR Apache-2.0 |
| [once_cell 1.21.4](https://crates.io/crates/once_cell/1.21.4) | MIT OR Apache-2.0 |
| [oneshot 0.2.1](https://crates.io/crates/oneshot/0.2.1) | MIT OR Apache-2.0 |
| [parking 2.2.1](https://crates.io/crates/parking/2.2.1) | Apache-2.0 OR MIT |
| [parking_lot_core 0.9.12](https://crates.io/crates/parking_lot_core/0.9.12) | MIT OR Apache-2.0 |
| [pastey 0.2.4](https://crates.io/crates/pastey/0.2.4) | MIT OR Apache-2.0 |
| [percent-encoding 2.3.2](https://crates.io/crates/percent-encoding/2.3.2) | MIT OR Apache-2.0 |
| [phf 0.14.0](https://crates.io/crates/phf/0.14.0) | MIT |
| [phf_generator 0.14.0](https://crates.io/crates/phf_generator/0.14.0) | MIT |
| [phf_macros 0.14.0](https://crates.io/crates/phf_macros/0.14.0) | MIT |
| [phf_shared 0.14.0](https://crates.io/crates/phf_shared/0.14.0) | MIT |
| [pin-project 1.2.0](https://crates.io/crates/pin-project/1.2.0) | Apache-2.0 OR MIT |
| [pin-project-internal 1.2.0](https://crates.io/crates/pin-project-internal/1.2.0) | Apache-2.0 OR MIT |
| [pin-project-lite 0.2.19](https://crates.io/crates/pin-project-lite/0.2.19) | Apache-2.0 OR MIT |
| [portable-atomic 1.15.0](https://crates.io/crates/portable-atomic/1.15.0) | Apache-2.0 OR MIT |
| [postcard 1.2.0](https://crates.io/crates/postcard/1.2.0) | MIT OR Apache-2.0 |
| [potential_utf 0.1.6](https://crates.io/crates/potential_utf/0.1.6) | Unicode-3.0 |
| [powerfmt 0.2.1](https://crates.io/crates/powerfmt/0.2.1) | MIT OR Apache-2.0 |
| [proc-macro-crate 3.5.0](https://crates.io/crates/proc-macro-crate/3.5.0) | MIT OR Apache-2.0 |
| [proc-macro2 1.0.109](https://crates.io/crates/proc-macro2/1.0.109) | MIT OR Apache-2.0 |
| [quote 1.0.47](https://crates.io/crates/quote/1.0.47) | MIT OR Apache-2.0 |
| [rand 0.10.5](https://crates.io/crates/rand/0.10.5) | MIT OR Apache-2.0 |
| [rand_core 0.10.1](https://crates.io/crates/rand_core/0.10.1) | MIT OR Apache-2.0 |
| [regex-automata 0.4.19](https://crates.io/crates/regex-automata/0.4.19) | MIT OR Apache-2.0 |
| [regex-syntax 0.8.12](https://crates.io/crates/regex-syntax/0.8.12) | MIT OR Apache-2.0 |
| [regress 0.12.0](https://crates.io/crates/regress/0.12.0) | MIT OR Apache-2.0 |
| [rustc-hash 2.1.5](https://crates.io/crates/rustc-hash/2.1.5) | Apache-2.0 OR MIT |
| [rustc_version 0.4.1](https://crates.io/crates/rustc_version/0.4.1) | MIT OR Apache-2.0 |
| [rustversion 1.0.23](https://crates.io/crates/rustversion/1.0.23) | MIT OR Apache-2.0 |
| [ryu 1.0.23](https://crates.io/crates/ryu/1.0.23) | Apache-2.0 OR BSL-1.0 |
| [ryu-js 1.0.4](https://crates.io/crates/ryu-js/1.0.4) | Apache-2.0 OR BSL-1.0 |
| [scopeguard 1.2.0](https://crates.io/crates/scopeguard/1.2.0) | MIT OR Apache-2.0 |
| [semver 1.0.28](https://crates.io/crates/semver/1.0.28) | MIT OR Apache-2.0 |
| [serde 1.0.230](https://crates.io/crates/serde/1.0.230) | MIT OR Apache-2.0 |
| [serde_core 1.0.230](https://crates.io/crates/serde_core/1.0.230) | MIT OR Apache-2.0 |
| [serde_derive 1.0.230](https://crates.io/crates/serde_derive/1.0.230) | MIT OR Apache-2.0 |
| [serde_json 1.0.157](https://crates.io/crates/serde_json/1.0.157) | MIT OR Apache-2.0 |
| [siphasher 1.0.6](https://crates.io/crates/siphasher/1.0.6) | MIT OR Apache-2.0 |
| [small_btree 0.1.0](https://crates.io/crates/small_btree/0.1.0) | Unlicense OR MIT |
| [smallvec 1.16.7](https://crates.io/crates/smallvec/1.16.7) | MIT OR Apache-2.0 |
| [stable_deref_trait 1.2.1](https://crates.io/crates/stable_deref_trait/1.2.1) | MIT OR Apache-2.0 |
| [static_assertions 1.1.0](https://crates.io/crates/static_assertions/1.1.0) | MIT OR Apache-2.0 |
| [strum 0.28.0](https://crates.io/crates/strum/0.28.0) | MIT |
| [strum_macros 0.28.0](https://crates.io/crates/strum_macros/0.28.0) | MIT |
| [syn 2.0.119](https://crates.io/crates/syn/2.0.119) | MIT OR Apache-2.0 |
| [syn 3.0.10](https://crates.io/crates/syn/3.0.10) | MIT OR Apache-2.0 |
| [synstructure 0.14.0](https://crates.io/crates/synstructure/0.14.0) | MIT |
| [sys-locale 0.3.2](https://crates.io/crates/sys-locale/0.3.2) | MIT OR Apache-2.0 |
| [tag_ptr 0.1.0](https://crates.io/crates/tag_ptr/0.1.0) | Unlicense OR MIT |
| [tap 1.0.1](https://crates.io/crates/tap/1.0.1) | MIT |
| [temporal_rs 0.2.6](https://crates.io/crates/temporal_rs/0.2.6) | MIT OR Apache-2.0 |
| [thin-vec 0.2.21](https://crates.io/crates/thin-vec/0.2.21) | MIT OR Apache-2.0 |
| [thiserror 2.0.24](https://crates.io/crates/thiserror/2.0.24) | MIT OR Apache-2.0 |
| [thiserror-impl 2.0.24](https://crates.io/crates/thiserror-impl/2.0.24) | MIT OR Apache-2.0 |
| [time 0.3.55](https://crates.io/crates/time/0.3.55) | MIT OR Apache-2.0 |
| [time-core 0.1.9](https://crates.io/crates/time-core/0.1.9) | MIT OR Apache-2.0 |
| [time-macros 0.2.32](https://crates.io/crates/time-macros/0.2.32) | MIT OR Apache-2.0 |
| [timezone_provider 0.2.6](https://crates.io/crates/timezone_provider/0.2.6) | MIT OR Apache-2.0 |
| [tinystr 0.8.5](https://crates.io/crates/tinystr/0.8.5) | Unicode-3.0 |
| [toml_datetime 1.1.3+spec-1.1.0](https://crates.io/crates/toml_datetime/1.1.3+spec-1.1.0) | MIT OR Apache-2.0 |
| [toml_edit 0.25.22+spec-1.1.0](https://crates.io/crates/toml_edit/0.25.22+spec-1.1.0) | MIT OR Apache-2.0 |
| [toml_parser 1.1.7+spec-1.1.0](https://crates.io/crates/toml_parser/1.1.7+spec-1.1.0) | MIT OR Apache-2.0 |
| [typeid 1.0.3](https://crates.io/crates/typeid/1.0.3) | MIT OR Apache-2.0 |
| [unicode-ident 1.0.27](https://crates.io/crates/unicode-ident/1.0.27) | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [url 2.5.9](https://crates.io/crates/url/2.5.9) | MIT OR Apache-2.0 |
| [utf16_iter 1.1.0](https://crates.io/crates/utf16_iter/1.1.0) | Apache-2.0 OR MIT |
| [utf8_iter 1.1.0](https://crates.io/crates/utf8_iter/1.1.0) | Apache-2.0 OR MIT |
| [utf_types 1.0.0](https://crates.io/crates/utf_types/1.0.0) | Apache-2.0 OR MIT |
| [windows-core 0.62.2](https://crates.io/crates/windows-core/0.62.2) | MIT OR Apache-2.0 |
| [windows-implement 0.60.2](https://crates.io/crates/windows-implement/0.60.2) | MIT OR Apache-2.0 |
| [windows-interface 0.59.3](https://crates.io/crates/windows-interface/0.59.3) | MIT OR Apache-2.0 |
| [windows-link 0.2.1](https://crates.io/crates/windows-link/0.2.1) | MIT OR Apache-2.0 |
| [windows-result 0.4.1](https://crates.io/crates/windows-result/0.4.1) | MIT OR Apache-2.0 |
| [windows-strings 0.5.1](https://crates.io/crates/windows-strings/0.5.1) | MIT OR Apache-2.0 |
| [winnow 1.0.5](https://crates.io/crates/winnow/1.0.5) | MIT |
| [write16 1.0.0](https://crates.io/crates/write16/1.0.0) | Apache-2.0 OR MIT |
| [writeable 0.6.4](https://crates.io/crates/writeable/0.6.4) | Unicode-3.0 |
| [xsum 0.1.6](https://crates.io/crates/xsum/0.1.6) | MIT |
| [yoke 0.8.4](https://crates.io/crates/yoke/0.8.4) | Unicode-3.0 |
| [yoke-derive 0.8.4](https://crates.io/crates/yoke-derive/0.8.4) | Unicode-3.0 |
| [zerofrom 0.1.8](https://crates.io/crates/zerofrom/0.1.8) | Unicode-3.0 |
| [zerofrom-derive 0.1.8](https://crates.io/crates/zerofrom-derive/0.1.8) | Unicode-3.0 |
| [zerotrie 0.2.5](https://crates.io/crates/zerotrie/0.2.5) | Unicode-3.0 |
| [zerovec 0.11.9](https://crates.io/crates/zerovec/0.11.9) | Unicode-3.0 |
| [zerovec-derive 0.11.7](https://crates.io/crates/zerovec-derive/0.11.7) | Unicode-3.0 |
| [zmij 1.0.23](https://crates.io/crates/zmij/1.0.23) | MIT |
