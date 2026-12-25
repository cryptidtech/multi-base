use std::fmt;
use std::io::{self, Read, Write};
use std::str::FromStr;

use anyhow::{Context, Error, Result, anyhow};
use clap::Parser;
use multi_base::Base;

/// The maximum number of stdin bytes the CLI reads.
///
/// The cap bounds memory use and the quadratic base-x decode work for
/// untrusted input. An input that exceeds the cap is an error: silently
/// truncating would encode or decode only a prefix of the caller's data.
const MAX_STDIN_BYTES: usize = 1_048_576;

#[derive(Parser, Debug)]
struct Opts {
    /// The mode
    #[command(subcommand)]
    mode: Mode,
}

#[derive(Parser, Debug)]
enum Mode {
    /// Encode data to multibase format
    Encode {
        /// The base to use for encoding.
        #[arg(short = 'b', long = "base", default_value = "base58btc")]
        base: StrBase,
        /// The data to encode. Reads from stdin if not provided.
        #[arg(short = 'i', long = "input")]
        input: Option<String>,
    },
    /// Decode multibase-encoded data
    Decode {
        /// The data to decode. Reads from stdin if not provided.
        #[arg(short = 'i', long = "input")]
        input: Option<String>,
    },
}

fn main() -> Result<()> {
    env_logger::init();
    let opts = Opts::parse();
    match opts.mode {
        Mode::Encode { base, input } => {
            let input_bytes = if let Some(s) = input {
                s.into_bytes()
            } else {
                let mut buf = read_stdin_bytes()?;
                trim_one_trailing_newline(&mut buf);
                buf
            };
            encode(base, &input_bytes)
        }
        Mode::Decode { input } => {
            let input_str = if let Some(s) = input {
                s
            } else {
                let mut buf = read_stdin_string()?;
                trim_one_trailing_newline_str(&mut buf);
                buf
            };
            decode(&input_str)
        }
    }
}

/// Read at most [`MAX_STDIN_BYTES`] bytes from stdin.
///
/// The reader is capped with [`io::Read::take`], and an input that exceeds
/// the cap fails with an error instead of being truncated silently.
fn read_stdin_bytes() -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut limited = io::stdin().take(MAX_STDIN_BYTES as u64 + 1);
    limited
        .read_to_end(&mut buf)
        .context("Failed to read input from stdin")?;
    if buf.len() > MAX_STDIN_BYTES {
        return Err(anyhow!(
            "stdin input exceeds the {MAX_STDIN_BYTES} byte limit"
        ));
    }
    Ok(buf)
}

/// Read at most [`MAX_STDIN_BYTES`] bytes from stdin as UTF-8.
fn read_stdin_string() -> Result<String> {
    let mut buf = String::new();
    let mut limited = io::stdin().take(MAX_STDIN_BYTES as u64 + 1);
    limited
        .read_to_string(&mut buf)
        .context("Failed to read input from stdin")?;
    if buf.len() > MAX_STDIN_BYTES {
        return Err(anyhow!(
            "stdin input exceeds the {MAX_STDIN_BYTES} byte limit"
        ));
    }
    Ok(buf)
}

/// Trim exactly one trailing newline (`\n`) byte from stdin input.
fn trim_one_trailing_newline(buf: &mut Vec<u8>) {
    if buf.last() == Some(&b'\n') {
        buf.pop();
    }
}

/// Trim exactly one trailing newline (`\n`) from a stdin string.
fn trim_one_trailing_newline_str(buf: &mut String) {
    if buf.ends_with('\n') {
        buf.pop();
    }
}

/// A wrapper around Base that provides string conversion.
///
/// This type enables parsing base names from command-line arguments
/// and displaying them in help text.
#[derive(Debug, Clone)]
struct StrBase(Base);

/// Generates Display and `FromStr` implementations for `StrBase` using a single source of truth.
///
/// This macro eliminates code duplication by defining the Base ↔ string mappings once
/// and generating both trait implementations from that definition.
macro_rules! impl_base_string_conversion {
    ( $($variant:ident => $string:literal),* $(,)? ) => {
        impl fmt::Display for StrBase {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let base_str = match self.0 {
                    $( Base::$variant => $string, )*
                };
                write!(f, "{}", base_str)
            }
        }

        impl FromStr for StrBase {
            type Err = Error;

            fn from_str(base_str: &str) -> Result<Self, Self::Err> {
                let base = match base_str {
                    $( $string => Ok(Base::$variant), )*
                    _ => {
                        let available = [ $($string),* ].join(", ");
                        return Err(anyhow!(
                            "Unknown base: {:?}\n\nAvailable bases:\n  {}",
                            base_str,
                            available
                        ));
                    }
                };
                base.map(Self)
            }
        }
    };
}

impl_base_string_conversion! {
    Identity => "identity",
    Base2 => "base2",
    Base8 => "base8",
    Base10 => "base10",
    Base16Lower => "base16",
    Base16Upper => "base16upper",
    Base32HexLower => "base32hex",
    Base32HexUpper => "base32hexupper",
    Base32HexPadLower => "base32hexpad",
    Base32HexPadUpper => "base32hexpadupper",
    Base32Lower => "base32",
    Base32Upper => "base32upper",
    Base32PadLower => "base32pad",
    Base32PadUpper => "base32padupper",
    Base32Z => "base32z",
    Base36Lower => "base36lower",
    Base36Upper => "base36upper",
    Base58Flickr => "base58flickr",
    Base58Btc => "base58btc",
    Base64 => "base64",
    Base64Pad => "base64pad",
    Base64Url => "base64url",
    Base64UrlPad => "base64urlpad",
    Base256Emoji => "base256emoji",
}

impl From<StrBase> for Base {
    fn from(base: StrBase) -> Self {
        base.0
    }
}

fn encode(base: StrBase, input: &[u8]) -> Result<()> {
    // Log the input length only: the input content must never enter the
    // logs (MB-05).
    log::debug!("Encode {} bytes with {base}", input.len());
    let result =
        multi_base::encode(base.into(), input).context("Failed to encode input")?;
    print!("{result}");
    io::stdout()
        .flush()
        .context("Failed to write encoded output to stdout")?;
    Ok(())
}

fn decode(input: &str) -> Result<()> {
    // Log the input length only; decode stays strict.
    log::debug!("Decode {} bytes", input.len());
    let (detected_base, result) = multi_base::decode(input, true)
        .context("Failed to decode input. Make sure it starts with a valid multibase prefix")?;

    io::stdout()
        .write_all(&result)
        .context("Failed to write decoded output to stdout")?;
    io::stdout().flush().context("Failed to flush stdout")?;
    log::debug!(
        "Wrote {} decoded bytes with base {detected_base:?}",
        result.len()
    );
    Ok(())
}
