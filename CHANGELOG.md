# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### CI

- Added a macOS build job covering aarch64-apple-darwin and x86_64-apple-darwin on the self-hosted macOS runner pool.

## [2.0.1] - 2026-12-30

### Security

- X4: the CI toolchains are pinned explicitly. The MSRV job installs
  toolchain 1.99.1 through the `toolchain` input of the action
  snapshot, runs `cargo +1.99.1 check --all-features`, and prints
  `rustc +1.99.1 --version`; the fuzz job states `toolchain: nightly`.
- XC-16: the audit workflow adds the license gate, running `cargo deny
  check advisories bans licenses sources` on the weekly cron.
- XC-15: the manifest lints forbid `unsafe` code
  (`unsafe_code = "forbid"`), and the redundant crate-root
  `deny(unsafe_code)` attribute is removed.
- XC-11: SECURITY.md documents the CI trust model: the self-hosted
  runners execute code from branches of this repository, forked pull
  requests do not run, and the maintainers accept this risk.

## [2.0.0] - 2026-12-25

### Security

- MB-01: added `MAX_DECODE_INPUT` (1 MiB of encoded body) and a length
  check in every decode entry point. An oversized input fails with the
  new error variant `Error::InputTooLarge` before any decoder runs, so
  the quadratic base-x decoders (Base10, Base36, Base58) are
  unreachable past the limit. The new `decode_with_limit(input,
  strict, max_len)` gives callers an explicit budget; `decode`,
  `decode_into`, `Base::decode`, and `EncodedString::decode` use the
  default limit.
- MB-02: documented the non-strict decode mode as lenient (it maps
  several strings to one value and is not injective) in the crate,
  free function, and `EncodedString` docs. Strict stays the default of
  `EncodedString::decode`.
- MB-03: `encode` is now fallible (`Result<String>`,
  `encode_into` `Result<()>`) with the infallible-wrappers-free
  companions `try_encode` and `try_encode_into`. The Identity codec
  rejects non-UTF-8 input with the new error variant
  `Error::IdentityInvalidUtf8` instead of silently replacing invalid
  bytes with U+FFFD.
- MB-04: `encode_to_validated` returns `Result<EncodedString>` and
  propagates the encode error. The `.expect()` on the library path is
  removed.
- MB-05: the `multibase` CLI reads at most 1 MiB of stdin with
  `Read::take` and exits with an error past the cap, trims exactly one
  trailing newline from piped input, and logs input lengths only.
  The input-echo debug logs are removed.
- MB-06: removed the empty `fuzz_target_1` stub and its `[[bin]]` row
  from the fuzz package. The three real targets remain and are linted
  and smoke-fuzzed in CI.

### CI

- XC-02: every workflow carries a top-level `permissions: contents:
  read` block and full commit-SHA pins for the actions.
- XC-01: every self-hosted job carries a fork-PR guard.
- XC-07/06: new `audit.yml` (weekly `cargo audit` and `cargo deny
  check advisories bans sources` with a committed `deny.toml`) and
  `fuzz.yml` (weekly 60 s smoke per fuzz target and target linting).
  The post-build `audit` job is removed from `rust.yml`.
- XC-04: lockfile updated: `serde_json` to 1.0.157, `rustix` to 1.1.6,
  `serde` to 1.0.230, `pin-project-lite` to 0.2.19. `cargo audit`
  reports zero advisories.
- Dependabot now also updates the `github-actions` ecosystem.
- Added the `--no-default-features` test job for the no_std feature
  set.

### Changed

- **BREAKING**: `encode` returns `Result<String>` and `encode_into`
  returns `Result<()>`. Use `try_encode`/`try_encode_into` for the
  explicit form. Use `?` or `.expect("encode")` at the call sites.
- **BREAKING**: `encode_to_validated` returns
  `Result<EncodedString>`.
- **BREAKING**: an encoded body longer than `MAX_DECODE_INPUT`
  (1,048,576 bytes) is rejected by `decode`, `decode_into`,
  `Base::decode`, and `EncodedString::decode`. Use
  `decode_with_limit` for a different budget.
- Version bump to 2.0.0. The API changes above are breaking, and the
  CLI input handling changed.

## [1.1.0] - 2026-10-08

### Changed
- Raised `rust-version` from 1.85 to 1.99 in `Cargo.toml`. The `cli` and
  `fuzz` manifests declare the same floor. The CI MSRV job now installs
  Rust 1.99.0. The README MSRV line reads 1.99. A minor release carries
  this change. A raised MSRV is possibly breaking under the Cargo book
  rules.
- Fixed the clippy 0.1.99 `assert_is_empty` findings in the integration
  and security tests. No public API changes.

## [1.0.4] - 2026-07-29

### Changed
- Rewrote `README.md`, `SECURITY.md`, and `CHANGELOG.md` in ASD-STE100
  strict mode. Removed marketing language, passive voice, and long
  sentences.
- Fixed `README.md` inaccuracies. The stale note that said the published
  version is `1.0.1` is removed. The install version now reads `1.1`.
  The test count now reads 142.
- Fixed `SECURITY.md` inaccuracies. The security changelog now lists
  1.0.2 and 1.0.3 changes. The stale "Last Updated" date is corrected.
  The reference to "the multibase crate" in the reporting section now
  says "the `multi-base` crate".

## [1.0.3] - 2026-07-16

### Security
- Removed the unmaintained `serde_cbor` dev-dependency. This addresses
  RUSTSEC-2021-0127.

### Changed
- Updated `SECURITY.md` to document the inline `Base256Emoji`
  implementation. The stale reference to the dropped `base256emoji`
  dependency is corrected.
- Updated `SECURITY.md` code examples to use `multi_base::` instead of
  the old `multibase::` module path.

## [1.0.2] - 2026-07-15

### Added

- `#![deny(unsafe_code)]` at the crate root. The library has no `unsafe`
  code. This lint enforces that at compile time.
- `#[inline]` on hot encode and decode paths. This covers `encode`,
  `decode`, `encode_into`, `decode_into`, `encode_to_validated`,
  `parse_encoded`, `Base::from_code`, `Base::code`, `Base::encode`,
  `Base::decode`, `Base::decode_into`, `EncodedString::base`,
  `EncodedString::as_str`, `EncodedString::decode`,
  `EncodedString::decode_with_strictness`, and the macro-generated
  `BaseCodec` implementations.
- `const fn` on `Base::from_code`, `Base::code`, and
  `EncodedString::base`.
- `#[must_use]` on `EncodedString::base`, `as_str`, and `into_inner`.
- `# Errors` doc sections on `decode()` and `Base::from_code`.
- `# Panics` doc section on `encode_to_validated()`.
- MSRV declared as `rust-version = "1.85"` in `Cargo.toml`. CI verifies
  the MSRV with a dedicated job.
- `cargo audit` job in CI.
- Clippy lint configuration. `[lints.clippy]` sets `pedantic`,
  `nursery`, and `cargo` groups to `warn`. `[lints.rust]` sets
  `unsafe_code` to `deny`.

### Changed

- Edition updated to 2024 from 2021. The `gen` keyword is now reserved.
  Benchmarks use `rng.r#gen()`.
- CLI fixed. `cli/Cargo.toml` and `cli/main.rs` updated from the
  legacy `multibase` dependency name to `multi-base`.
- Fuzz targets fixed. `fuzz/Cargo.toml` and fuzz targets updated from
  the legacy `multibase` name to `multi-base`. Edition 2024 and lint
  config added.
- `Error::eq` merged identical match arms into a single pattern.
- Backticked `rfc4648` in base-variant doc comments.

## [1.0.1] - 2026-07-13

### Changed

- Synced from the bettersign workspace (`bs-multibase` 0.7.0).
- Renamed the crate from `bs-multibase` to `multi-base`.
- Reimplemented `Base256Emoji` inline. Dropped the external
  `base256emoji` dependency.
- Initial published release on crates.io as `multi-base`.

### Added

- Zero-copy APIs: `encode_into()` and `decode_into()` for buffer reuse.
- `encode()` optimization. Pre-allocates exact capacity instead of
  `insert(0, char)`.
- `EncodedString` newtype. A validated multibase-encoded string type.
  Implements `FromStr`, `TryFrom<String>`, `TryFrom<&str>`, `AsRef<str>`,
  and `Display`. Gives `decode()` and `decode_with_strictness()`
  methods.
- Convenience functions: `encode_to_validated()` and `parse_encoded()`.
- 16 property-based tests for round-trip, determinism, and buffer-reuse
  invariants.
- Error handling tests for all base types.
- Concurrency tests for parallel operation verification.
- Enhanced benchmarks for all base types and sizes.
- Macro documentation for `build_base_enum`, `derive_base_encoding`,
  and `derive_base_x` macros.
- Macro hygiene with `$crate::` prefixes.
- CLI migrated from structopt 0.3 to clap v4.
- CLI deduplication. Unified Base and string mappings with a macro.
- CLI error messages. Context added to all error paths. Unknown bases
  list all available options.
- 17 security tests: large inputs, malformed input, buffer-reuse
  safety, concurrent operations, and resource exhaustion.
- Fuzzing infrastructure with `cargo-fuzz`. Targets: `fuzz_decode`,
  `fuzz_encode`, and `fuzz_roundtrip`.
- `SECURITY.md` with security review results, best practices, and
  vulnerability reporting process.
- `CONCURRENCY.md` with thread safety guarantees and concurrent usage
  patterns.
- 20 thread safety tests with compile-time `Send` and `Sync` assertions
  and a 2000-operation stress test.

### Changed (1.0.1)

- BREAKING: Error type uses `thiserror` instead of a manual
  implementation. `#[non_exhaustive]` added for forward compatibility.
- BREAKING: Identity encoding uses lossy UTF-8 conversion instead of
  panicking. Invalid UTF-8 bytes are replaced with U+FFFD. They do not
  round-trip.
- Updated from Rust 2018 to Rust 2021.
- Added SPDX-License-Identifier headers to all source files.
- Enhanced public item documentation with performance characteristics,
  usage examples, and error conditions.

### Fixed (1.0.1)

- Panic in Identity encoding on invalid UTF-8. Now uses lossy
  conversion.
- O(n) string reallocation in `encode()`.
- Error context lost during conversions.
- Rustdoc warnings and broken links.

## [1.0.0] - Previous Release

Initial stable release with basic multibase functionality.

### Features
- Support for 24 base encodings.
- Strict and permissive decoding modes.
- `no_std` support with `alloc`.
- Basic error handling.
- CLI tool.

## Compatibility

### Minimum Supported Rust Version (MSRV)

Rust 1.85 (Edition 2024).

### Platform Support

- Linux
- macOS
- Windows
- WebAssembly (wasm32)
- `no_std` environments (with `alloc`)

### Breaking Changes in 1.0.1

1. Error type structure changed. Uses `thiserror`.
2. Identity encoding no longer panics. Uses lossy conversion.
3. `#[non_exhaustive]` added to `Error` enum.
4. Edition updated to 2021.

[1.1.0]: https://github.com/cryptidtech/multi-base/compare/v1.0.4...v1.1.0
[2.0.0]: https://github.com/cryptidtech/multi-base/compare/v1.1.0...v2.0.0
[1.0.4]: https://github.com/cryptidtech/multi-base/compare/v1.0.3...v1.0.4
[1.0.3]: https://github.com/cryptidtech/multi-base/compare/v1.0.2...v1.0.3
[1.0.2]: https://github.com/cryptidtech/multi-base/compare/v1.0.1...v1.0.2
[1.0.1]: https://github.com/cryptidtech/multi-base/releases/tag/v1.0.1
[1.0.0]: https://github.com/multiformats/rust-multibase/releases/tag/v1.0.0