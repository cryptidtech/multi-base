// SPDX-License-Identifier: MIT

//! # multibase
//!
//! Implementation of [multibase](https://github.com/multiformats/multibase) in Rust.
//!
//! ## Decode input limits
//!
//! [`decode`], [`decode_into`], [`Base::decode`], and
//! [`EncodedString::decode`] accept at most [`MAX_DECODE_INPUT`] bytes of
//! encoded body by default. Use [`decode_with_limit`] (or
//! [`Base::decode_with_limit`]) for an explicit budget. Oversized inputs
//! fail with [`Error::InputTooLarge`] before any decoder runs, so the
//! quadratic base-x decoders (Base10, Base36, Base58) never start on an
//! oversized body.
//!
//! ## Strict and lenient decoding
//!
//! The `strict` flag selects the acceptance contract:
//!
//! - Strict (`strict = true`) accepts only the canonical encoding of a
//!   value. It is the right mode for untrusted input and the default of
//!   [`EncodedString::decode`].
//! - Lenient (`strict = false`) trades that guarantee for tolerance: it
//!   maps several strings to one value, for example the Base16 variant
//!   `faBCD` next to the canonical `fabcd`. Lenient decoding is not
//!   injective, so two different strings can produce the same bytes.

#![deny(missing_docs)]
#![deny(unsafe_code)]
// The `build_base_enum!` macro generates doc comments containing base alphabet
// strings (e.g. `ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/`)
// and variant names like `Base256Emoji`, which clippy::doc_markdown flags. These
// are intentional alphabet literals, not identifiers requiring backticks.
#![allow(clippy::doc_markdown)]
#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(not(feature = "std"))]
extern crate alloc;

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};

mod base;
pub mod encoded;
mod encoding;
mod error;
mod impls;

pub use self::base::Base;
pub use self::encoded::EncodedString;
pub use self::error::{Error, Result};

/// The default maximum length, in bytes of the encoded body, accepted by
/// [`decode`], [`decode_into`], [`Base::decode`], and
/// [`EncodedString::decode`].
///
/// The body is the string after the base code prefix. Use
/// [`decode_with_limit`] for an explicit budget.
///
/// The base-x decoders (Base10, Base36, Base58) run one bigint pass per
/// symbol, so their decode cost grows with the square of the body length.
/// Inputs longer than this limit fail with [`Error::InputTooLarge`]
/// before any decoder runs.
pub const MAX_DECODE_INPUT: usize = 1_048_576;

/// Reject an input longer than `max_len` bytes before any decoder runs.
#[inline]
pub(crate) const fn check_decode_len(len: usize, max_len: usize) -> Result<()> {
    if len > max_len {
        return Err(Error::InputTooLarge { len, max: max_len });
    }
    Ok(())
}

/// Decode the base string with the default input limit
/// ([`MAX_DECODE_INPUT`]).
///
/// # Strict and lenient mode
///
/// Strict mode (`strict = true`) accepts only the canonical encoding of a
/// value. Lenient mode (`strict = false`) maps several strings to one
/// value and is not injective; see the crate documentation. Untrusted
/// input must use strict mode.
///
/// # Examples
///
/// ```
/// use multi_base::{Base, decode};
///
/// assert_eq!(
///     decode("zCn8eVZg", true).unwrap(),
///     (Base::Base58Btc, b"hello".to_vec())
/// );
///
/// // Lenient mode accepts the non-canonical Base16 variant `faBCD`:
/// assert!(decode("faBCD", true).is_err());
/// assert_eq!(
///     decode("faBCD", false).unwrap(),
///     (Base::Base16Lower, vec![0xab, 0xcd])
/// );
/// ```
///
/// # Errors
///
/// Returns an error if:
/// - The input string is empty ([`Error::EmptyInput`])
/// - The base code prefix is unknown ([`Error::UnknownBase`])
/// - The encoded data is invalid for the detected base
/// - The encoded body is longer than [`MAX_DECODE_INPUT`] bytes
///   ([`Error::InputTooLarge`])
#[inline]
pub fn decode<T: AsRef<str>>(input: T, strict: bool) -> Result<(Base, Vec<u8>)> {
    decode_with_limit(input, strict, MAX_DECODE_INPUT)
}

/// Decode the base string with an explicit per-call input limit.
///
/// `max_len` counts the bytes of the encoded body, the part after the base
/// code prefix. Inputs longer than `max_len` fail with
/// [`Error::InputTooLarge`] before any decoder runs, which bounds the
/// quadratic base-x decode work for untrusted input.
///
/// # Examples
///
/// ```
/// use multi_base::{Base, decode_with_limit};
///
/// // A body of 7 bytes passes a budget of 7:
/// assert_eq!(
///     decode_with_limit("zCn8eVZg", true, 7).unwrap(),
///     (Base::Base58Btc, b"hello".to_vec())
/// );
///
/// // A tighter budget rejects the same input before decoding:
/// assert!(decode_with_limit("zCn8eVZg", true, 0).is_err());
/// ```
///
/// # Errors
///
/// Returns an error if:
/// - The input string is empty ([`Error::EmptyInput`])
/// - The base code prefix is unknown ([`Error::UnknownBase`])
/// - The encoded data is invalid for the detected base
/// - The encoded body is longer than `max_len` bytes
///   ([`Error::InputTooLarge`])
#[inline]
pub fn decode_with_limit<T: AsRef<str>>(
    input: T,
    strict: bool,
    max_len: usize,
) -> Result<(Base, Vec<u8>)> {
    let input = input.as_ref();
    let code = input.chars().next().ok_or(Error::EmptyInput)?;
    let base = Base::from_code(code)?;
    let decoded = base.decode_with_limit(&input[code.len_utf8()..], strict, max_len)?;
    Ok((base, decoded))
}

/// Encode with the given byte slice to base string.
///
/// This is the short alias of [`try_encode`]. Encoding fails for the
/// Identity base when the input is not valid UTF-8; every other base
/// encodes infallibly.
///
/// # Examples
///
/// ```
/// use multi_base::{Base, encode};
///
/// assert_eq!(encode(Base::Base58Btc, b"hello").unwrap(), "zCn8eVZg");
/// ```
///
/// # Errors
///
/// Returns
/// [`Error::IdentityInvalidUtf8`](crate::error::Error::IdentityInvalidUtf8)
/// when the Identity base receives bytes that are not valid UTF-8.
///
/// # Performance
///
/// This function pre-allocates the exact capacity needed and constructs the
/// result string efficiently by prepending the base code without requiring
/// reallocation or memory moves.
#[inline]
pub fn encode<T: AsRef<[u8]>>(base: Base, input: T) -> Result<String> {
    try_encode(base, input)
}

/// Encode with the given byte slice to a multibase string.
///
/// Identity is lossless only for valid UTF-8. This function rejects
/// non-UTF-8 input instead of silently substituting U+FFFD, which is the
/// data-loss behavior of the old infallible Identity encode.
///
/// # Examples
///
/// ```
/// use multi_base::{Base, try_encode};
///
/// // Every base except Identity encodes infallibly:
/// assert_eq!(try_encode(Base::Base16Lower, b"hi").unwrap(), "f6869");
///
/// // Identity accepts valid UTF-8:
/// assert_eq!(try_encode(Base::Identity, b"hi").unwrap(), "\0hi");
///
/// // Identity rejects invalid UTF-8 instead of rewriting it:
/// assert!(try_encode(Base::Identity, [0xFF_u8]).is_err());
/// ```
///
/// # Errors
///
/// Returns
/// [`Error::IdentityInvalidUtf8`](crate::error::Error::IdentityInvalidUtf8)
/// when the Identity base receives bytes that are not valid UTF-8.
#[inline]
pub fn try_encode<T: AsRef<[u8]>>(base: Base, input: T) -> Result<String> {
    let encoded = base.encode(input)?;
    let code = base.code();

    // Pre-allocate exact size needed: code length + encoded length
    // This is much faster than insert(0) which requires moving all bytes
    let mut result = String::with_capacity(code.len_utf8() + encoded.len());
    result.push(code);
    result.push_str(&encoded);
    Ok(result)
}

/// Encode with the given byte slice to base string, writing into an existing buffer.
///
/// This is the short alias of [`try_encode_into`] that reuses an existing
/// `String` buffer, avoiding allocations when encoding multiple values in
/// a loop.
///
/// The buffer will be cleared before encoding, then filled with the base code prefix
/// followed by the encoded data. A failed encode leaves the buffer
/// untouched.
///
/// # Examples
///
/// ```
/// use multi_base::{Base, encode_into};
///
/// let mut buffer = String::new();
///
/// // Encode multiple values reusing the same buffer
/// encode_into(Base::Base58Btc, b"hello", &mut buffer).unwrap();
/// assert_eq!(buffer, "zCn8eVZg");
///
/// encode_into(Base::Base64, b"world", &mut buffer).unwrap();
/// assert_eq!(buffer, "md29ybGQ");
/// ```
///
/// # Errors
///
/// Returns
/// [`Error::IdentityInvalidUtf8`](crate::error::Error::IdentityInvalidUtf8)
/// when the Identity base receives bytes that are not valid UTF-8.
///
/// # Performance
///
/// When encoding many values, this function can be significantly faster than
/// [`encode`] as it reuses the allocated buffer instead of allocating a new
/// String for each encoding operation.
#[inline]
pub fn encode_into<T: AsRef<[u8]>>(base: Base, input: T, buffer: &mut String) -> Result<()> {
    try_encode_into(base, input, buffer)
}

/// Encode into an existing buffer with an explicit fallible contract.
///
/// Identity is lossless only for valid UTF-8. This function rejects
/// non-UTF-8 input instead of silently substituting U+FFFD, and a failed
/// encode leaves the buffer untouched.
///
/// # Examples
///
/// ```
/// use multi_base::{Base, try_encode_into};
///
/// let mut buffer = String::from("stale");
/// let invalid: &[u8] = &[0xFF];
///
/// try_encode_into(Base::Identity, invalid, &mut buffer).unwrap_err();
/// assert_eq!(buffer, "stale", "a failed encode leaves the buffer untouched");
/// ```
///
/// # Errors
///
/// Returns
/// [`Error::IdentityInvalidUtf8`](crate::error::Error::IdentityInvalidUtf8)
/// when the Identity base receives bytes that are not valid UTF-8.
#[inline]
pub fn try_encode_into<T: AsRef<[u8]>>(base: Base, input: T, buffer: &mut String) -> Result<()> {
    let encoded = base.encode(input)?;
    let code = base.code();

    // Clear and reserve exact capacity needed
    buffer.clear();
    buffer.reserve(code.len_utf8() + encoded.len());
    buffer.push(code);
    buffer.push_str(&encoded);
    Ok(())
}

/// Decode the base string, writing the result into an existing buffer.
///
/// This is a zero-copy variant of [`decode`] that reuses an existing `Vec<u8>` buffer,
/// avoiding allocations when decoding multiple values in a loop.
///
/// The buffer will be cleared before decoding, then filled with the decoded bytes.
/// Returns the base encoding that was detected from the prefix.
///
/// # Examples
///
/// ```
/// use multi_base::{Base, decode_into};
///
/// let mut buffer = Vec::new();
///
/// // Decode multiple values reusing the same buffer
/// let base = decode_into("zCn8eVZg", true, &mut buffer).unwrap();
/// assert_eq!(base, Base::Base58Btc);
/// assert_eq!(buffer, b"hello");
///
/// let base = decode_into("md29ybGQ", true, &mut buffer).unwrap();
/// assert_eq!(base, Base::Base64);
/// assert_eq!(buffer, b"world");
/// ```
///
/// # Performance
///
/// When decoding many values, this function can be significantly faster than
/// [`decode`] as it reuses the allocated buffer instead of allocating a new
/// `Vec<u8>` for each decoding operation.
///
/// # Errors
///
/// Returns an error if:
/// - The input string is empty
/// - The base code prefix is unknown
/// - The encoded data is invalid for the specified base
/// - The encoded body is longer than [`MAX_DECODE_INPUT`] bytes
///   ([`Error::InputTooLarge`])
#[inline]
pub fn decode_into<T: AsRef<str>>(input: T, strict: bool, buffer: &mut Vec<u8>) -> Result<Base> {
    let input = input.as_ref();
    let code = input.chars().next().ok_or(Error::EmptyInput)?;
    let base = Base::from_code(code)?;
    base.decode_into(&input[code.len_utf8()..], strict, buffer)?;
    Ok(base)
}

/// Encode with the given byte slice and return a validated `EncodedString`.
///
/// This is a convenience function that combines [`try_encode`] with
/// [`EncodedString::new`], providing type-level guarantees that the returned
/// string is a valid multibase encoding.
///
/// # Examples
///
/// ```
/// use multi_base::{Base, encode_to_validated};
///
/// let encoded = encode_to_validated(Base::Base58Btc, b"hello").unwrap();
/// assert_eq!(encoded.base(), Base::Base58Btc);
/// assert_eq!(encoded.as_str(), "zCn8eVZg");
///
/// // Decode directly from the validated string
/// let decoded = encoded.decode().unwrap();
/// assert_eq!(decoded, b"hello");
/// ```
///
/// # Performance
///
/// This function has the same performance characteristics as [`try_encode`].
/// The validation overhead is negligible (just checking the base code).
///
/// # Errors
///
/// Returns the [`try_encode`] error when encoding fails (the Identity base
/// on non-UTF-8 input), or the [`EncodedString::new`] error when the
/// encoded string fails validation.
#[inline]
pub fn encode_to_validated<T: AsRef<[u8]>>(base: Base, input: T) -> Result<EncodedString> {
    let encoded_str = try_encode(base, input)?;
    EncodedString::new(encoded_str)
}

/// Parse a multibase string into a validated `EncodedString`.
///
/// This is equivalent to [`EncodedString::new`] but provides a standalone
/// function for consistency with other API functions.
///
/// # Examples
///
/// ```
/// use multi_base::{Base, parse_encoded};
///
/// let encoded = parse_encoded("zCn8eVZg").unwrap();
/// assert_eq!(encoded.base(), Base::Base58Btc);
/// ```
///
/// # Errors
///
/// Returns an error if:
/// - The input string is empty
/// - The base code prefix is unknown
#[inline]
pub fn parse_encoded<T: AsRef<str>>(input: T) -> Result<EncodedString> {
    EncodedString::new(input.as_ref())
}
