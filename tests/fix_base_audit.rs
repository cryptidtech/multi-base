// SPDX-License-Identifier: MIT

//! Phase 2 security-audit fixes for multi-base (plan 0005, MB-01 to MB-06).
//!
//! Every test is named for its register row:
//!
//! - MB-01: the default decode input limit rejects oversized inputs before
//!   any quadratic base-x work starts; `decode_with_limit` carries the
//!   explicit budget.
//! - MB-02: strict mode keeps rejecting non-canonical variants; lenient mode
//!   is documented and maps several strings to one value.
//! - MB-03: Identity `encode` is fallible and rejects non-UTF-8 input
//!   instead of silently substituting U+FFFD.
//! - MB-04: `encode_to_validated` propagates errors instead of `expect`-ing.
//! - MB-05: the CLI caps stdin, trims one trailing newline, and never
//!   echoes input content.
//! - MB-06: the empty `fuzz_target_1` stub is gone from `fuzz/Cargo.toml`
//!   and `fuzz_targets/`.

use std::io::Write;
use std::process::{Command, Stdio};

use multi_base::{
    Base, EncodedString, Error, MAX_DECODE_INPUT, decode, decode_into, decode_with_limit, encode,
    encode_to_validated, parse_encoded, try_encode, try_encode_into,
};

const CLI_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/cli");

/// Locate an already-built `multibase` CLI binary for the CLI tests, in
/// order:
///
/// 1. `MB05_CLI_BIN`: an explicit path from CI or the developer;
/// 2. `target/<triple>/debug/multibase` (or `target/debug/multibase` for
///    a default-host build): a binary the CI job built for the matrix
///    target before running the tests;
/// 3. `cli/target/<triple>/debug/multibase` (and the default-host
///    variant): a binary produced with a `cd cli && cargo build`, which
///    lands in the CLI workspace's own target directory.
///
/// `None` falls back to a nested `cargo run` carrying the outer target
/// triple (see [`current_target_triple`]).
///
/// A nested build inside a cross-compiled test job resolves the nested
/// build's host toolchain through the test process' own architecture,
/// and fails to link on some CI runners; reusing an already-built
/// binary avoids it.
fn cli_binary() -> Option<String> {
    let explicit = std::env::var("MB05_CLI_BIN");
    if let Some(path) = explicit.as_deref().ok().filter(|path| !path.is_empty()) {
        if std::path::Path::new(path).exists() {
            return Some(path.to_string());
        }
        eprintln!("MB05_CLI_BIN is set but the binary is missing: {path}");
    }
    let subdir = current_target_triple()
        .map_or_else(|| "debug".to_string(), |triple| format!("{triple}/debug"));
    let manifest = env!("CARGO_MANIFEST_DIR");
    let mut candidates = vec![
        format!("{manifest}/target/{subdir}/multibase"),
        format!("{manifest}/cli/target/{subdir}/multibase"),
    ];
    if subdir != "debug" {
        candidates.push(format!("{manifest}/target/debug/multibase"));
        candidates.push(format!("{manifest}/cli/target/debug/multibase"));
    }
    candidates
        .into_iter()
        .find(|path| std::path::Path::new(path).exists())
}

/// The target triple of the current test build, derived from the test
/// binary path (`<target-dir>/<triple>/debug/deps/...` under
/// `cargo test --target <triple>`). `None` for a default-host build,
/// whose path has no target-triple segment.
///
/// The nested CLI builds must use the same target as the outer test
/// build: cross-compiled CI jobs run under a different host than the
/// matrix target, and a default-host nested build fails to link there.
fn current_target_triple() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let s = exe.to_str()?;
    let deps = s.rfind("/deps/")?;
    let debug = &s[..deps];
    let seg_end = debug.rfind('/')?;
    let triple_start = debug[..seg_end].rfind('/')? + 1;
    let triple = &debug[triple_start..seg_end];
    if triple.is_empty() || triple == "debug" || triple == "release" {
        return None;
    }
    Some(triple.to_string())
}

/// The result of one CLI invocation.
struct CliRun {
    exit: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Run the `multibase` CLI binary: prefer an already-built binary (see
/// [`cli_binary`]); when none exists, build it through a nested
/// `cargo run` that carries the same `--target` triple as the outer
/// test build.
///
/// A large `stdin` payload never blocks the test: the writer runs in a
/// separate thread and ignores `EPIPE`, which happens when the child exits
/// early after rejecting the capped input.
fn run_cli(args: &[&str], stdin: Option<Vec<u8>>, debug_logs: bool) -> CliRun {
    let mut cmd = cli_binary().map_or_else(
        || {
            let mut cmd = Command::new("cargo");
            cmd.current_dir(CLI_DIR)
                .args(["run", "--quiet", "--bin", "multibase"]);
            if let Some(triple) = current_target_triple() {
                cmd.args(["--target", &triple]);
            }
            cmd.arg("--");
            cmd
        },
        Command::new,
    );
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if debug_logs {
        cmd.env("RUST_LOG", "debug");
    }
    if stdin.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let mut child = cmd.spawn().expect("spawn multibase CLI");
    let writer = stdin.map(|data| {
        let mut piped = child.stdin.take().expect("piped stdin");
        std::thread::spawn(move || {
            // The child may close the pipe early; a write error is fine.
            let _ = piped.write_all(&data);
        })
    });
    let output = child.wait_with_output().expect("wait for multibase CLI");
    if let Some(writer) = writer {
        let _ = writer.join();
    }
    CliRun {
        exit: output.status.code().unwrap_or(-1),
        stdout: output.stdout,
        stderr: output.stderr,
    }
}

// ---------------------------------------------------------------- MB-01 ---

/// MB-01: `decode` uses [`MAX_DECODE_INPUT`] and fails with
/// [`Error::InputTooLarge`] before the quadratic base-x decoder runs. The
/// oversized input is a few MiB, which used to hang the decoder for over
/// 60 s; the length check answers in linear time.
#[test]
fn mb01_default_limit_rejects_oversized_input() {
    let oversized = format!("z{}", "z".repeat(MAX_DECODE_INPUT + 1));
    let err = decode(&oversized, true).unwrap_err();
    assert!(
        matches!(
            err,
            Error::InputTooLarge {
                len,
                max: MAX_DECODE_INPUT
            } if len == MAX_DECODE_INPUT + 1
        ),
        "expected InputTooLarge, got {err:?}"
    );
    assert!(
        matches!(decode(&oversized, false), Err(Error::InputTooLarge { .. })),
        "the limit applies permissively too"
    );
}

/// MB-01: `decode_with_limit` carries an explicit budget. A limit of zero
/// rejects even a small body, and a limit that covers the body decodes it.
#[test]
fn mb01_decode_with_limit_custom_budget() {
    let encoded = "zCn8eVZg"; // body: "Cn8eVZg" (7 bytes)
    assert!(
        matches!(
            decode_with_limit(encoded, true, 0),
            Err(Error::InputTooLarge { len: 7, max: 0 })
        ),
        "a zero budget rejects any body"
    );
    assert_eq!(
        decode_with_limit(encoded, true, 7).unwrap(),
        (Base::Base58Btc, b"hello".to_vec())
    );
}

/// MB-01: the limit check precedes the decoder on every entry point:
/// `decode_into` and [`EncodedString::decode`].
#[test]
fn mb01_limit_covers_decode_into_and_encoded_string() {
    let oversized = format!("m{}", "A".repeat(MAX_DECODE_INPUT + 1));
    let mut buffer = Vec::new();
    assert!(
        matches!(
            decode_into(&oversized, true, &mut buffer),
            Err(Error::InputTooLarge { .. })
        ),
        "decode_into must honour the limit"
    );
    let validated = EncodedString::new(&oversized).unwrap();
    assert!(
        matches!(validated.decode(), Err(Error::InputTooLarge { .. })),
        "EncodedString::decode must honour the limit"
    );
}

/// MB-01: small inputs still decode through the default path.
#[test]
fn mb01_small_inputs_still_decode() {
    let encoded = encode(Base::Base58Btc, b"hello").unwrap();
    assert_eq!(
        decode(&encoded, true).unwrap(),
        (Base::Base58Btc, b"hello".to_vec())
    );
}

// ---------------------------------------------------------------- MB-02 ---

/// MB-02: strict mode rejects the non-canonical variant `faBCD`; lenient
/// mode (`strict = false`) maps it to the same bytes as the canonical
/// `fabcd`. Several strings decode to one value in lenient mode, so it is
/// not injective. Untrusted input must use strict mode.
#[test]
fn mb02_lenient_mode_maps_variants_and_strict_rejects_them() {
    assert!(
        decode("faBCD", true).is_err(),
        "strict mode must reject the uppercase variant"
    );
    assert_eq!(
        decode("faBCD", false).unwrap(),
        (Base::Base16Lower, vec![0xab, 0xcd]),
        "lenient mode accepts the non-canonical variant"
    );
    assert_eq!(
        decode_with_limit("faBCD", false, MAX_DECODE_INPUT).unwrap(),
        (Base::Base16Lower, vec![0xab, 0xcd]),
        "the explicit-limit API carries the same lenient behavior"
    );
    let validated = EncodedString::new("faBCD").unwrap();
    assert!(
        validated.decode().is_err(),
        "EncodedString::decode keeps strict as the default"
    );
}

// ---------------------------------------------------------------- MB-03 ---

/// MB-03: Identity `encode` is fallible and returns an error for non-UTF-8
/// input instead of silently substituting U+FFFD.
#[test]
fn mb03_identity_encode_rejects_invalid_utf8() {
    let invalid: &[u8] = &[0xFF, 0xFE, 0xFA];
    assert!(
        matches!(
            try_encode(Base::Identity, invalid),
            Err(Error::IdentityInvalidUtf8)
        ),
        "try_encode must reject non-UTF-8 Identity input"
    );
    assert!(
        matches!(
            encode(Base::Identity, invalid),
            Err(Error::IdentityInvalidUtf8)
        ),
        "encode must reject non-UTF-8 Identity input"
    );
    let mut buffer = "stale-content".to_string();
    assert!(
        matches!(
            try_encode_into(Base::Identity, invalid, &mut buffer),
            Err(Error::IdentityInvalidUtf8)
        ),
        "try_encode_into must reject non-UTF-8 Identity input"
    );
    assert_eq!(
        buffer, "stale-content",
        "a failed encode_into must leave the buffer untouched"
    );
}

/// MB-03: valid UTF-8 Identity values still round-trip byte for byte.
#[test]
fn mb03_identity_valid_utf8_round_trips() {
    for text in ["hello", "世界 🦀", ""] {
        let encoded = try_encode(Base::Identity, text.as_bytes()).unwrap();
        assert!(encoded.starts_with('\0'), "Identity code is a NUL prefix");
        assert_eq!(
            decode(&encoded, true).unwrap(),
            (Base::Identity, text.as_bytes().to_vec()),
            "valid UTF-8 Identity keeps its round-trip"
        );
    }
}

// ---------------------------------------------------------------- MB-04 ---

/// MB-04: `encode_to_validated` propagates the structured error instead of
/// `expect`-ing on the encoded prefix. The reachable failure is the
/// Identity encoder on non-UTF-8 input; a panic is no longer possible.
#[test]
fn mb04_encode_to_validated_propagates_errors() {
    let invalid: &[u8] = &[0xFF, 0xFE, 0xFD];
    assert!(
        matches!(
            encode_to_validated(Base::Identity, invalid),
            Err(Error::IdentityInvalidUtf8)
        ),
        "the error path must return Err, not panic"
    );
}

/// MB-04: the success path still returns a validated string.
#[test]
fn mb04_encode_to_validated_ok_path() {
    let validated = encode_to_validated(Base::Base16Lower, b"hello").unwrap();
    assert_eq!(validated.base(), Base::Base16Lower);
    assert_eq!(validated.decode().unwrap(), b"hello".to_vec());
    // `parse_encoded` stays the parse API.
    assert_eq!(
        parse_encoded(validated.as_str()).unwrap().base(),
        Base::Base16Lower
    );
}

// ---------------------------------------------------------------- MB-05 ---

/// MB-05: the CLI still handles a 100 KiB piped input and writes only the
/// decoded bytes. The input content must never appear in stdout or stderr.
#[test]
fn mb05_cli_100kib_input_succeeds() {
    let mut input = vec![b'f'];
    input.extend(std::iter::repeat_n(b'a', 100_000));
    let run = run_cli(&["decode"], Some(input), false);
    assert_eq!(
        run.exit,
        0,
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        run.stdout.len(),
        50_000,
        "100k hex chars decode to 50k bytes"
    );
    assert!(
        run.stdout.iter().all(|&b| b == 0xAA),
        "a body of 'a' pairs decodes to 0xAA bytes"
    );
}

/// MB-05: the CLI caps stdin. A 2 MiB piped input is rejected with a
/// non-zero exit, an empty stdout, and a length-based error message.
#[test]
fn mb05_cli_stdin_cap_rejects_oversized_input() {
    let input = vec![0_u8; 2 * 1024 * 1024];
    let run = run_cli(&["encode", "-b", "base16"], Some(input), false);
    assert_ne!(
        run.exit,
        0,
        "the stdin cap must reject a 2 MiB input; stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.stdout.is_empty(), "no partial output past the cap");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("limit"), "stderr: {stderr}");
}

/// MB-05: the CLI logs lengths only. The `-i` input content must not show
/// up in the debug logs.
#[test]
fn mb05_cli_encode_debug_logs_only_lengths() {
    let run = run_cli(&["encode", "-b", "base16", "-i", "hello"], None, true);
    assert_eq!(
        run.exit,
        0,
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        !stderr.contains("hello"),
        "stderr must not echo the input content: {stderr}"
    );
    assert!(
        stderr.contains("5 bytes"),
        "stderr must log the input length instead: {stderr}"
    );
}

/// MB-05: the stdin decode path trims exactly one trailing newline, keeps
/// the strict default, and logs only lengths.
#[test]
fn mb05_cli_decode_debug_logs_only_lengths_and_trims_newline() {
    let run = run_cli(&["decode"], Some(b"\0hello\n".to_vec()), true);
    assert_eq!(
        run.exit,
        0,
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        run.stdout, b"hello",
        "one trailing newline must be trimmed, decode stays strict"
    );
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        !stderr.contains("hello"),
        "stderr must not echo the input content: {stderr}"
    );
}

// ---------------------------------------------------------------- MB-06 ---

/// MB-06: the empty `fuzz_target_1` stub is deleted from the fuzz package:
/// no `[[bin]]` row in `fuzz/Cargo.toml` and no target file on disk.
#[test]
fn mb06_fuzz_stub_removed() {
    let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/fuzz/Cargo.toml"))
        .expect("read fuzz/Cargo.toml");
    assert!(
        !manifest.contains("fuzz_target_1"),
        "fuzz/Cargo.toml must not declare fuzz_target_1"
    );
    assert!(
        !std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fuzz/fuzz_targets/fuzz_target_1.rs"
        ))
        .exists(),
        "the fuzz_target_1 stub file must be deleted"
    );
}
