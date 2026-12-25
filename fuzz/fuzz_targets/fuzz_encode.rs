#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_base::Base;

fuzz_target!(|data: &[u8]| {
    // Test encoding with all base types
    let bases = [
        Base::Identity,
        Base::Base2,
        Base::Base8,
        Base::Base10,
        Base::Base16Lower,
        Base::Base16Upper,
        Base::Base32Lower,
        Base::Base32Upper,
        Base::Base32PadLower,
        Base::Base32PadUpper,
        Base::Base32HexLower,
        Base::Base32HexUpper,
        Base::Base32HexPadLower,
        Base::Base32HexPadUpper,
        Base::Base32Z,
        Base::Base36Lower,
        Base::Base36Upper,
        Base::Base58Flickr,
        Base::Base58Btc,
        Base::Base64,
        Base::Base64Pad,
        Base::Base64Url,
        Base::Base64UrlPad,
        Base::Base256Emoji,
    ];

    // Limit data size to keep fuzzing fast (Base58 is slow on large inputs)
    let limited_data = if data.len() > 1000 {
        &data[..1000]
    } else {
        data
    };

    for base in &bases {
        // Identity encoding rejects non-UTF-8 input; every other base
        // encodes infallibly.
        match multi_base::encode(*base, limited_data) {
            Ok(encoded) => assert!(!encoded.is_empty(), "empty encode result"),
            Err(_) => assert_eq!(*base, Base::Identity),
        }

        // Test encode_into
        let mut buffer = String::new();
        match multi_base::encode_into(*base, limited_data, &mut buffer) {
            Ok(()) => assert!(!buffer.is_empty(), "empty encode_into buffer"),
            Err(_) => assert_eq!(*base, Base::Identity),
        }

        // Test encode_to_validated
        match multi_base::encode_to_validated(*base, limited_data) {
            Ok(validated) => assert_eq!(validated.base(), *base),
            Err(_) => assert_eq!(*base, Base::Identity),
        }
    }

    // The goal is to ensure no panics occur on arbitrary input
});
