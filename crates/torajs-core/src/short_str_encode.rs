//! Compile-time short-string NaN-box encoding: the runtime's encoder,
//! read from the shared layout crate so the two cannot drift.

pub use torajs_abi::nanbox::{
    SHORT_STR_CAP, SHORT_STR_TAG, try_box_short_str as encode_short_str_literal,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_literal_encodes_with_len_zero() {
        assert_eq!(encode_short_str_literal(b""), Some(0x0001_0000_0000_0000));
    }

    #[test]
    fn ascii_5_bytes_encodes_full_payload() {
        // "abcde" → top16=0x0001, len=5, bytes little-endian.
        let v = encode_short_str_literal(b"abcde").unwrap();
        assert_eq!(v & 0xFFFF_0000_0000_0000, SHORT_STR_TAG);
        assert_eq!((v >> 40) & 0xFF, 5);
        assert_eq!(v & 0xFF, 0x61); // byte 0 = 'a'
        assert_eq!((v >> 32) & 0xFF, 0x65); // byte 4 = 'e'
    }

    #[test]
    fn six_bytes_falls_through() {
        assert_eq!(encode_short_str_literal(b"abcdef"), None);
    }

    #[test]
    fn multibyte_utf8_fits_when_byte_len_bounded() {
        // "中" = 3 UTF-8 bytes, fits.
        let v = encode_short_str_literal("中".as_bytes()).unwrap();
        assert_eq!((v >> 40) & 0xFF, 3);
        // "中文" = 6 bytes, over cap.
        assert_eq!(encode_short_str_literal("中文".as_bytes()), None);
    }
}
