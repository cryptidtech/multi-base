# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| 2.0.x   | :white_check_mark: |
| < 2.0   | :x: |

## Reporting a Vulnerability

Report vulnerabilities by email to dwg@linuxprogrammer.org. Do not file
public issues in this repo.

## CI Trust Model

The CI runs on self-hosted runners. Those runners execute code from
branches of this same repository, so a pushed branch builds on them
with repository-scoped permissions. The `if:` guards exclude forked
pull requests: a fork pull request never runs on the self-hosted pool.
The maintainers accept the remaining same-repository trust risk
(this records the accepted risk of audit finding XC-11).

## Security Review of 2.0.0

This document describes the security posture of the `multi-base` crate
2.0.0. It gives guidance for users on security considerations.

### Areas Reviewed

1. Decode amplification. Fixed in 2.0.0.
   - The base-x decoders (Base10, Base36, Base58) are quadratic in the
     length of the encoded body.
   - Every decode entry point rejects an encoded body longer than
     `MAX_DECODE_INPUT` (1,048,576 bytes) with `Error::InputTooLarge`
     before any decoder runs.
   - Applications that need larger inputs call `decode_with_limit` and
     give the budget themselves.
   - Risk: Low. The check is a length compare, so the quadratic path is
     unreachable at the default limit.

2. Resource exhaustion. Consider.
   - Decode inputs over the limit are rejected. Encode inputs consume
     proportional memory and are not capped in the library.
   - The `multibase` CLI reads at most 1,048,576 bytes of stdin with
     `std::io::Read::take` and exits with an error past the cap.
   - Recommendation: applications that hold untrusted input for encode
     also set their own size limit.

3. Input validation. Complete.
   - Empty inputs return `Error::EmptyInput`.
   - Unknown base codes return `Error::UnknownBase`.
   - Malformed encoded data is rejected by the base decoders.
   - All validation goes through `Result` types.
   - Risk: None. Input validation at all boundaries.

4. Identity encoding. Fixed in 2.0.0.
   - Identity is lossless only for valid UTF-8.
   - `encode` of Identity returns `Error::IdentityInvalidUtf8` for
     non-UTF-8 input. The crate does not replace invalid bytes with
     U+FFFD any more.
   - For data that is not valid UTF-8, use a different base encoding
     (for example Base64).
   - Risk: None. The lossy data-loss path is removed.

5. Panic conditions. Safe.
   - `encode_to_validated` returns a `Result`. The crate has no
     `.expect()` on the library code paths for arbitrary input.
   - All decode operations return `Result`.
   - Empty inputs return `Error::EmptyInput`. Invalid base codes return
     `Error::UnknownBase`.
   - Risk: Minimal. Library functions do not panic on arbitrary input.

## Security Best Practices for Users

### 1. Strict Decoding

Use strict decoding for untrusted input. `decode(input, true)` accepts
only the canonical encoding of a value. Lenient mode
(`decode(input, false)`) maps several strings to one value, so it is
not injective. See the crate documentation for details.

### 2. Input Size Limits

Decode inputs are capped at `MAX_DECODE_INPUT` (1 MiB of encoded body)
by default. For a different budget, use `decode_with_limit`:

```rust
use multi_base::{decode_with_limit, MAX_DECODE_INPUT};

// A 32 MiB budget for a trusted internal service:
let (base, data) = decode_with_limit(input, true, 32 * MAX_DECODE_INPUT)?;
```

The same 1 MiB cap applies to the `multibase` CLI stdin reader. The CLI
trims one trailing newline from piped input and logs input lengths
only, never input content.

### 3. Error Handling

Handle errors. Do not expose detailed error messages to untrusted
parties:

```rust
match multi_base::decode(untrusted_input, true) {
    Ok((base, data)) => {
        // Process data
    }
    Err(_) => {
        // Log the error internally. Return a generic error to the user.
    }
}
```

### 4. Identity Encoding

Identity encodes valid UTF-8 text only:

```rust
// Identity is for UTF-8 text only
let text_encoded = multi_base::encode(Base::Identity, b"valid utf-8 text")?;

// Non-UTF-8 input is an error. Use Base64 for binary data.
let binary_encoded = multi_base::encode(Base::Base64, binary_data)?;
```

## Security Testing

The crate has 17 security tests in `tests/security.rs` and one test per
audit finding in `tests/fix_base_audit.rs`. They cover:

- Decode size limits (`Error::InputTooLarge` before the quadratic path).
- Large input handling (up to 1 MB).
- Malformed and malicious input patterns.
- Buffer reuse safety.
- Concurrent operation safety.
- Resource exhaustion resistance.
- Invalid UTF-8 handling in Identity.
- Empty and truncated input handling.

Run security tests:

```bash
cargo test --test security
cargo test --test fix_base_audit
```

## Fuzzing

The crate is fuzzed with `cargo-fuzz`. Fuzz targets:

1. `fuzz_decode` — Decode arbitrary strings. Checks for panics on any
   input.
2. `fuzz_encode` — Encode arbitrary bytes. Checks for panics on any
   binary data.
3. `fuzz_roundtrip` — Encode and decode round-trip. Checks encode and
   decode consistency.

The CI fuzz workflow runs a 60 s smoke per target on a weekly schedule.

```bash
# Install cargo-fuzz
cargo install cargo-fuzz

# Run fuzz tests
cargo fuzz run fuzz_decode
cargo fuzz run fuzz_encode
cargo fuzz run fuzz_roundtrip
```

## Dependency Security

The crate depends on:

- `base-x` (0.3) — Variable-radix base encoding.
- `data-encoding` (2.11) — Standard base encodings.
- `thiserror` (2.0) — Error handling.

The `Base256Emoji` codec is implemented inline. The external
`base256emoji` dependency was dropped. See `CHANGELOG.md`.

CI runs `cargo audit`, `cargo deny check advisories bans sources`
(`deny.toml` is committed in the repo), and Dependabot updates the
Cargo and GitHub Actions ecosystems weekly.

## Security Guarantees

### What the Crate Guarantees

- No panics on arbitrary untrusted input.
- Memory safety. No unsafe code is used.
- Decode inputs stay under the configured limit.
- Input validation at all boundaries.
- Thread-safe operations. All types are `Send + Sync`.
- Error information without exposure of internal state.

### What the Crate Does Not Guarantee

- The CLI is hardened for stdin, but shell quoting is the caller's job.
- An uncapped encode path. Applications that encode untrusted data set
  their own limits.
- Constant-time operations. The crate is not for cryptographic use.

## Changelog of Security-Related Changes

### Version 2.0.0
- Added `MAX_DECODE_INPUT` (1 MiB) and `Error::InputTooLarge`. Every
  decode entry point checks the encoded body length before the
  decoders run (this closes the quadratic base-x decode
  amplification).
- Added `decode_with_limit` for an explicit per-call budget.
- Documented the strict and lenient decode modes. Strict stays the
  default of `EncodedString::decode`.
- Made `encode` fallible: `try_encode` and `try_encode_into` reject
  non-UTF-8 Identity input with `Error::IdentityInvalidUtf8`. The
  lossy U+FFFD rewrite is removed.
- `encode_to_validated` returns a `Result`. The `.expect()` is
  removed.
- The `multibase` CLI caps stdin at 1 MiB with `Read::take`, trims one
  trailing newline from piped input, and logs input lengths only.
- Removed the empty `fuzz_target_1` stub from the fuzz package. The
  three real targets stay and run in CI on a schedule.
- Updated `serde_json` to 1.0.157, `rustix` to 1.1.6, `serde` to
  1.0.230, and `pin-project-lite` to 0.2.19 in the lockfile.

### Version 1.0.3
- Updated `SECURITY.md` code examples to use `multi_base::` instead of
  the old `multibase::` module path.
- Corrected the stale `base256emoji` dependency reference.

### Version 1.0.2
- Added `#![deny(unsafe_code)]` at the crate root.
- Added clippy lint configuration with `unsafe_code = "deny"`.
- Added `cargo audit` job in CI.

### Version 1.0.1
- Fixed Identity encoding panic risk. Now uses lossy UTF-8 conversion.
- Migrated to `thiserror` for error handling.
- Added 17 security tests.
- Added this `SECURITY.md` document.

### Version 1.0.0
- Initial release with basic security considerations.
