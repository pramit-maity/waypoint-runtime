# Third-party code

The [engine notices](engine/THIRD-PARTY.md) cover the shared Waypoint JS dependencies, customized Boa sources and toolchain notices. This table covers additional normal and build dependencies on Linux and Windows. Source links identify the upstream releases. [License texts](notices.txt) include bundled notices. The MPL 2.0 text also applies to selectors. The alloc-no-stdlib repository license covers its alloc-stdlib subcrate.

The MIT-licensed dom_query 0.30.1 is included under vendor/dom_query. Its local changes add scoped matching and specificity calculation in src/matcher.rs and gate a Markdown-specific iterator helper in src/node/iters.rs. The original copyright notice accompanies the source.

This copy of component 10 adds an optional web module source callback in engine/src/engine.rs and engine/src/modules.rs and function-body declaration validation in engine/vendor/boa_parser/src/parser/function/mod.rs. The engine's original release documentation and test evidence still describe its earlier standalone build.

| Package source | Declared license |
|---|---|
| [adler2 2.0.1](https://crates.io/crates/adler2/2.0.1) | 0BSD OR MIT OR Apache-2.0 |
| [aead 0.5.2](https://crates.io/crates/aead/0.5.2) | MIT OR Apache-2.0 |
| [aes 0.8.4](https://crates.io/crates/aes/0.8.4) | MIT OR Apache-2.0 |
| [aes-gcm 0.10.3](https://crates.io/crates/aes-gcm/0.10.3) | Apache-2.0 OR MIT |
| [alloc-no-stdlib 3.0.0](https://crates.io/crates/alloc-no-stdlib/3.0.0) | BSD-3-Clause |
| [alloc-stdlib 0.3.0](https://crates.io/crates/alloc-stdlib/0.3.0) | BSD-3-Clause |
| [async-compression 0.4.55](https://crates.io/crates/async-compression/0.4.55) | MIT OR Apache-2.0 |
| [atomic-waker 1.1.2](https://crates.io/crates/atomic-waker/1.1.2) | Apache-2.0 OR MIT |
| [base16ct 0.2.0](https://crates.io/crates/base16ct/0.2.0) | Apache-2.0 OR MIT |
| [base64 0.23.1](https://crates.io/crates/base64/0.23.1) | MIT OR Apache-2.0 |
| [base64ct 1.8.3](https://crates.io/crates/base64ct/1.8.3) | Apache-2.0 OR MIT |
| [bit-set 0.11.1](https://crates.io/crates/bit-set/0.11.1) | Apache-2.0 OR MIT |
| [bit-vec 0.10.2](https://crates.io/crates/bit-vec/0.10.2) | Apache-2.0 OR MIT |
| [block-buffer 0.10.4](https://crates.io/crates/block-buffer/0.10.4) | MIT OR Apache-2.0 |
| [brotli 9.1.6](https://crates.io/crates/brotli/9.1.6) | BSD-3-Clause AND MIT |
| [brotli-decompressor 6.4.2](https://crates.io/crates/brotli-decompressor/6.4.2) | BSD-3-Clause/MIT |
| [bytes 1.12.2](https://crates.io/crates/bytes/1.12.2) | MIT |
| [chacha20 0.9.1](https://crates.io/crates/chacha20/0.9.1) | Apache-2.0 OR MIT |
| [chacha20poly1305 0.10.1](https://crates.io/crates/chacha20poly1305/0.10.1) | Apache-2.0 OR MIT |
| [cipher 0.4.4](https://crates.io/crates/cipher/0.4.4) | MIT OR Apache-2.0 |
| [compression-codecs 0.4.50](https://crates.io/crates/compression-codecs/0.4.50) | MIT OR Apache-2.0 |
| [compression-core 0.4.34](https://crates.io/crates/compression-core/0.4.34) | MIT OR Apache-2.0 |
| [const-oid 0.9.6](https://crates.io/crates/const-oid/0.9.6) | Apache-2.0 OR MIT |
| [cookie 0.18.4](https://crates.io/crates/cookie/0.18.4) | MIT OR Apache-2.0 |
| [cookie_store 0.22.1](https://crates.io/crates/cookie_store/0.22.1) | MIT OR Apache-2.0 |
| [core_detect 1.0.0](https://crates.io/crates/core_detect/1.0.0) | MIT/Apache-2.0 |
| [cpufeatures 0.2.17](https://crates.io/crates/cpufeatures/0.2.17) | MIT OR Apache-2.0 |
| [crc32fast 1.5.6](https://crates.io/crates/crc32fast/1.5.6) | MIT OR Apache-2.0 |
| [crypto-bigint 0.5.5](https://crates.io/crates/crypto-bigint/0.5.5) | Apache-2.0 OR MIT |
| [crypto-common 0.1.7](https://crates.io/crates/crypto-common/0.1.7) | MIT OR Apache-2.0 |
| [csscolorparser 0.7.2](https://crates.io/crates/csscolorparser/0.7.2) | MIT OR Apache-2.0 |
| [cssparser 0.38.0](https://crates.io/crates/cssparser/0.38.0) | MPL-2.0 |
| [cssparser-macros 0.7.1](https://crates.io/crates/cssparser-macros/0.7.1) | MPL-2.0 |
| [ctr 0.9.2](https://crates.io/crates/ctr/0.9.2) | MIT OR Apache-2.0 |
| [curve25519-dalek 4.1.4](https://crates.io/crates/curve25519-dalek/4.1.4) | BSD-3-Clause |
| [curve25519-dalek-derive 0.1.1](https://crates.io/crates/curve25519-dalek-derive/0.1.1) | MIT/Apache-2.0 |
| [data-encoding 2.11.1](https://crates.io/crates/data-encoding/2.11.1) | MIT |
| [data-url 0.3.2](https://crates.io/crates/data-url/0.3.2) | MIT OR Apache-2.0 |
| [der 0.7.10](https://crates.io/crates/der/0.7.10) | Apache-2.0 OR MIT |
| [derive_more 2.1.1](https://crates.io/crates/derive_more/2.1.1) | MIT |
| [derive_more-impl 2.1.1](https://crates.io/crates/derive_more-impl/2.1.1) | MIT |
| [digest 0.10.7](https://crates.io/crates/digest/0.10.7) | MIT OR Apache-2.0 |
| [document-features 0.2.12](https://crates.io/crates/document-features/0.2.12) | MIT OR Apache-2.0 |
| [dom_query 0.30.1](https://crates.io/crates/dom_query/0.30.1) | MIT |
| [dtoa 1.0.11](https://crates.io/crates/dtoa/1.0.11) | MIT OR Apache-2.0 |
| [dtoa-short 0.3.5](https://crates.io/crates/dtoa-short/0.3.5) | MPL-2.0 |
| [ecdsa 0.16.9](https://crates.io/crates/ecdsa/0.16.9) | Apache-2.0 OR MIT |
| [ed25519 2.2.3](https://crates.io/crates/ed25519/2.2.3) | Apache-2.0 OR MIT |
| [ed25519-dalek 2.2.0](https://crates.io/crates/ed25519-dalek/2.2.0) | BSD-3-Clause |
| [elliptic-curve 0.13.8](https://crates.io/crates/elliptic-curve/0.13.8) | Apache-2.0 OR MIT |
| [encoding_rs 0.8.44](https://crates.io/crates/encoding_rs/0.8.44) | (Apache-2.0 OR MIT) AND BSD-3-Clause |
| [ff 0.13.1](https://crates.io/crates/ff/0.13.1) | MIT/Apache-2.0 |
| [flate2 1.2.0](https://crates.io/crates/flate2/1.2.0) | MIT OR Apache-2.0 |
| [fnv 1.0.7](https://crates.io/crates/fnv/1.0.7) | Apache-2.0 / MIT |
| [futures-channel 0.3.34](https://crates.io/crates/futures-channel/0.3.34) | MIT OR Apache-2.0 |
| [futures-sink 0.3.34](https://crates.io/crates/futures-sink/0.3.34) | MIT OR Apache-2.0 |
| [futures-task 0.3.34](https://crates.io/crates/futures-task/0.3.34) | MIT OR Apache-2.0 |
| [futures-util 0.3.34](https://crates.io/crates/futures-util/0.3.34) | MIT OR Apache-2.0 |
| [generic-array 0.14.7](https://crates.io/crates/generic-array/0.14.7) | MIT |
| [getrandom 0.2.17](https://crates.io/crates/getrandom/0.2.17) | MIT OR Apache-2.0 |
| [getrandom 0.3.4](https://crates.io/crates/getrandom/0.3.4) | MIT OR Apache-2.0 |
| [ghash 0.5.1](https://crates.io/crates/ghash/0.5.1) | Apache-2.0 OR MIT |
| [group 0.13.0](https://crates.io/crates/group/0.13.0) | MIT/Apache-2.0 |
| [h2 0.4.21](https://crates.io/crates/h2/0.4.21) | MIT |
| [hkdf 0.12.4](https://crates.io/crates/hkdf/0.12.4) | MIT OR Apache-2.0 |
| [hmac 0.12.1](https://crates.io/crates/hmac/0.12.1) | MIT OR Apache-2.0 |
| [html5ever 0.40.1](https://crates.io/crates/html5ever/0.40.1) | MIT OR Apache-2.0 |
| [http 1.6.0](https://crates.io/crates/http/1.6.0) | MIT OR Apache-2.0 |
| [http-body 1.1.0](https://crates.io/crates/http-body/1.1.0) | MIT |
| [http-body-util 0.1.5](https://crates.io/crates/http-body-util/0.1.5) | MIT |
| [httparse 1.10.1](https://crates.io/crates/httparse/1.10.1) | MIT OR Apache-2.0 |
| [hyper 1.13.1](https://crates.io/crates/hyper/1.13.1) | MIT |
| [hyper-rustls 0.27.11](https://crates.io/crates/hyper-rustls/0.27.11) | Apache-2.0 OR ISC OR MIT |
| [hyper-util 0.1.22](https://crates.io/crates/hyper-util/0.1.22) | MIT |
| [inout 0.1.4](https://crates.io/crates/inout/0.1.4) | MIT OR Apache-2.0 |
| [ipnet 2.12.3](https://crates.io/crates/ipnet/2.12.3) | MIT OR Apache-2.0 |
| [lazy_static 1.5.1](https://crates.io/crates/lazy_static/1.5.1) | MIT OR Apache-2.0 |
| [litrs 1.1.0](https://crates.io/crates/litrs/1.1.0) | MIT OR Apache-2.0 |
| [log 0.4.35](https://crates.io/crates/log/0.4.35) | MIT OR Apache-2.0 |
| [markup5ever 0.40.0](https://crates.io/crates/markup5ever/0.40.0) | MIT OR Apache-2.0 |
| [miniz_oxide 0.9.1](https://crates.io/crates/miniz_oxide/0.9.1) | MIT OR Zlib OR Apache-2.0 |
| [mio 1.2.6](https://crates.io/crates/mio/1.2.6) | MIT |
| [multiversion_no_op 1.0.0](https://crates.io/crates/multiversion_no_op/1.0.0) | Apache-2.0 OR MIT |
| [new_debug_unreachable 1.0.6](https://crates.io/crates/new_debug_unreachable/1.0.6) | MIT |
| [num-bigint-dig 0.8.6](https://crates.io/crates/num-bigint-dig/0.8.6) | MIT/Apache-2.0 |
| [num-iter 0.1.46](https://crates.io/crates/num-iter/0.1.46) | MIT OR Apache-2.0 |
| [opaque-debug 0.3.1](https://crates.io/crates/opaque-debug/0.3.1) | MIT OR Apache-2.0 |
| [p256 0.13.2](https://crates.io/crates/p256/0.13.2) | Apache-2.0 OR MIT |
| [p384 0.13.1](https://crates.io/crates/p384/0.13.1) | Apache-2.0 OR MIT |
| [parking_lot 0.12.5](https://crates.io/crates/parking_lot/0.12.5) | MIT OR Apache-2.0 |
| [paste 1.0.15](https://crates.io/crates/paste/1.0.15) | MIT OR Apache-2.0 |
| [pem-rfc7468 0.7.0](https://crates.io/crates/pem-rfc7468/0.7.0) | Apache-2.0 OR MIT |
| [phf 0.11.3](https://crates.io/crates/phf/0.11.3) | MIT |
| [phf_codegen 0.14.0](https://crates.io/crates/phf_codegen/0.14.0) | MIT |
| [phf_generator 0.11.3](https://crates.io/crates/phf_generator/0.11.3) | MIT |
| [phf_macros 0.11.3](https://crates.io/crates/phf_macros/0.11.3) | MIT |
| [phf_shared 0.11.3](https://crates.io/crates/phf_shared/0.11.3) | MIT |
| [pkcs1 0.7.5](https://crates.io/crates/pkcs1/0.7.5) | Apache-2.0 OR MIT |
| [pkcs5 0.7.1](https://crates.io/crates/pkcs5/0.7.1) | Apache-2.0 OR MIT |
| [pkcs8 0.10.2](https://crates.io/crates/pkcs8/0.10.2) | Apache-2.0 OR MIT |
| [poly1305 0.8.0](https://crates.io/crates/poly1305/0.8.0) | Apache-2.0 OR MIT |
| [polyval 0.6.2](https://crates.io/crates/polyval/0.6.2) | Apache-2.0 OR MIT |
| [ppv-lite86 0.2.21](https://crates.io/crates/ppv-lite86/0.2.21) | MIT OR Apache-2.0 |
| [precomputed-hash 0.1.1](https://crates.io/crates/precomputed-hash/0.1.1) | MIT |
| [primeorder 0.13.6](https://crates.io/crates/primeorder/0.13.6) | Apache-2.0 OR MIT |
| [psl-types 2.0.11](https://crates.io/crates/psl-types/2.0.11) | MIT/Apache-2.0 |
| [publicsuffix 2.3.0](https://crates.io/crates/publicsuffix/2.3.0) | MIT/Apache-2.0 |
| [rand 0.8.8](https://crates.io/crates/rand/0.8.8) | MIT OR Apache-2.0 |
| [rand 0.9.5](https://crates.io/crates/rand/0.9.5) | MIT OR Apache-2.0 |
| [rand_chacha 0.3.1](https://crates.io/crates/rand_chacha/0.3.1) | MIT OR Apache-2.0 |
| [rand_chacha 0.9.0](https://crates.io/crates/rand_chacha/0.9.0) | MIT OR Apache-2.0 |
| [rand_core 0.6.4](https://crates.io/crates/rand_core/0.6.4) | MIT OR Apache-2.0 |
| [rand_core 0.9.5](https://crates.io/crates/rand_core/0.9.5) | MIT OR Apache-2.0 |
| [reqwest 0.12.28](https://crates.io/crates/reqwest/0.12.28) | MIT OR Apache-2.0 |
| [rfc6979 0.4.0](https://crates.io/crates/rfc6979/0.4.0) | Apache-2.0 OR MIT |
| [rsa 0.9.10](https://crates.io/crates/rsa/0.9.10) | MIT OR Apache-2.0 |
| [rustls 0.23.49](https://crates.io/crates/rustls/0.23.49) | Apache-2.0 OR ISC OR MIT |
| [rustls-pki-types 1.16.0](https://crates.io/crates/rustls-pki-types/1.16.0) | MIT OR Apache-2.0 |
| [rustls-rustcrypto 0.0.2-alpha](https://crates.io/crates/rustls-rustcrypto/0.0.2-alpha) | MIT OR Apache-2.0 |
| [rustls-webpki 0.102.8](https://crates.io/crates/rustls-webpki/0.102.8) | ISC |
| [rustls-webpki 0.103.17](https://crates.io/crates/rustls-webpki/0.103.17) | ISC |
| [sec1 0.7.3](https://crates.io/crates/sec1/0.7.3) | Apache-2.0 OR MIT |
| [selectors 0.41.0](https://crates.io/crates/selectors/0.41.0) | MPL-2.0 |
| [serde_urlencoded 0.7.1](https://crates.io/crates/serde_urlencoded/0.7.1) | MIT/Apache-2.0 |
| [servo_arc 0.5.0](https://crates.io/crates/servo_arc/0.5.0) | MIT OR Apache-2.0 |
| [sha1 0.10.7](https://crates.io/crates/sha1/0.10.7) | MIT OR Apache-2.0 |
| [sha2 0.10.9](https://crates.io/crates/sha2/0.10.9) | MIT OR Apache-2.0 |
| [signature 2.2.0](https://crates.io/crates/signature/2.2.0) | Apache-2.0 OR MIT |
| [simd-adler32 0.3.10](https://crates.io/crates/simd-adler32/0.3.10) | MIT |
| [simdutf8 0.1.5](https://crates.io/crates/simdutf8/0.1.5) | MIT OR Apache-2.0 |
| [slab 0.4.12](https://crates.io/crates/slab/0.4.12) | MIT |
| [socket2 0.6.7](https://crates.io/crates/socket2/0.6.7) | MIT OR Apache-2.0 |
| [spin 0.9.9](https://crates.io/crates/spin/0.9.9) | MIT |
| [spki 0.7.3](https://crates.io/crates/spki/0.7.3) | Apache-2.0 OR MIT |
| [string_cache 0.11.0](https://crates.io/crates/string_cache/0.11.0) | MIT OR Apache-2.0 |
| [string_cache_codegen 0.11.2](https://crates.io/crates/string_cache_codegen/0.11.2) | MIT OR Apache-2.0 |
| [subtle 2.6.1](https://crates.io/crates/subtle/2.6.1) | BSD-3-Clause |
| [sync_wrapper 1.0.3](https://crates.io/crates/sync_wrapper/1.0.3) | Apache-2.0 |
| [tendril 0.5.1](https://crates.io/crates/tendril/0.5.1) | MIT OR Apache-2.0 |
| [tokio 1.55.0](https://crates.io/crates/tokio/1.55.0) | MIT |
| [tokio-rustls 0.26.6](https://crates.io/crates/tokio-rustls/0.26.6) | MIT OR Apache-2.0 |
| [tokio-util 0.7.20](https://crates.io/crates/tokio-util/0.7.20) | MIT |
| [tower 0.5.3](https://crates.io/crates/tower/0.5.3) | MIT |
| [tower-http 0.6.11](https://crates.io/crates/tower-http/0.6.11) | MIT |
| [tower-layer 0.3.3](https://crates.io/crates/tower-layer/0.3.3) | MIT |
| [tower-service 0.3.3](https://crates.io/crates/tower-service/0.3.3) | MIT |
| [tracing 0.1.45](https://crates.io/crates/tracing/0.1.45) | MIT |
| [tracing-core 0.1.37](https://crates.io/crates/tracing-core/0.1.37) | MIT |
| [try-lock 0.2.5](https://crates.io/crates/try-lock/0.2.5) | MIT |
| [tungstenite 0.28.0](https://crates.io/crates/tungstenite/0.28.0) | MIT OR Apache-2.0 |
| [typenum 1.20.1](https://crates.io/crates/typenum/1.20.1) | MIT OR Apache-2.0 |
| [universal-hash 0.5.1](https://crates.io/crates/universal-hash/0.5.1) | MIT OR Apache-2.0 |
| [untrusted 0.9.0](https://crates.io/crates/untrusted/0.9.0) | ISC |
| [utf-8 0.7.6](https://crates.io/crates/utf-8/0.7.6) | MIT OR Apache-2.0 |
| [version_check 0.9.5](https://crates.io/crates/version_check/0.9.5) | MIT/Apache-2.0 |
| [want 0.3.2](https://crates.io/crates/want/0.3.2) | MIT |
| [web_atoms 0.3.0](https://crates.io/crates/web_atoms/0.3.0) | MIT OR Apache-2.0 |
| [webpki-roots 1.0.12](https://crates.io/crates/webpki-roots/1.0.12) | CDLA-Permissive-2.0 |
| [windows-link 0.101.0](https://crates.io/crates/windows-link/0.101.0) | MIT OR Apache-2.0 |
| [windows-sys 0.61.2](https://crates.io/crates/windows-sys/0.61.2) | MIT OR Apache-2.0 |
| [x25519-dalek 2.0.1](https://crates.io/crates/x25519-dalek/2.0.1) | BSD-3-Clause |
| [zerocopy 0.8.66](https://crates.io/crates/zerocopy/0.8.66) | BSD-2-Clause OR Apache-2.0 OR MIT |
| [zeroize 1.9.2](https://crates.io/crates/zeroize/1.9.2) | Apache-2.0 OR MIT |
| [zeroize_derive 1.5.0](https://crates.io/crates/zeroize_derive/1.5.0) | Apache-2.0 OR MIT |
