//! Byte order of a DataView access: assembling the bytes read into a
//! bit pattern, and splitting a bit pattern into the bytes to write.

use crate::width::Width;

/// The byte order of one access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteOrder {
    Little,
    Big,
}

/// The value of the first `w` bytes of `bytes` read in `order`,
/// zero-extended. The remaining bytes are ignored.
#[inline]
pub const fn assemble(bytes: [u8; 8], w: Width, order: ByteOrder) -> u64 {
    let n = w.bytes();
    let mut bits = 0u64;
    let mut i = 0;
    while i < n {
        let b = match order {
            ByteOrder::Little => bytes[n - 1 - i],
            ByteOrder::Big => bytes[i],
        };
        bits = (bits << 8) | b as u64;
        i += 1;
    }
    bits
}

/// The `w` bytes that store `bits` in `order`, at the start of the
/// array; the rest of the array is zero.
#[inline]
pub const fn split(bits: u64, w: Width, order: ByteOrder) -> [u8; 8] {
    let n = w.bytes();
    let mut out = [0u8; 8];
    let mut i = 0;
    while i < n {
        let b = (bits >> (8 * i)) as u8;
        match order {
            ByteOrder::Little => out[i] = b,
            ByteOrder::Big => out[n - 1 - i] = b,
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: u64 = 0x0102_0304_0506_0708;

    #[test]
    fn split_lays_out_bytes_in_order() {
        assert_eq!(
            split(V, Width::W1, ByteOrder::Little),
            [8, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            split(V, Width::W1, ByteOrder::Big),
            [8, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            split(V, Width::W2, ByteOrder::Little),
            [8, 7, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            split(V, Width::W2, ByteOrder::Big),
            [7, 8, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            split(V, Width::W4, ByteOrder::Little),
            [8, 7, 6, 5, 0, 0, 0, 0]
        );
        assert_eq!(
            split(V, Width::W4, ByteOrder::Big),
            [5, 6, 7, 8, 0, 0, 0, 0]
        );
        assert_eq!(
            split(V, Width::W8, ByteOrder::Little),
            [8, 7, 6, 5, 4, 3, 2, 1]
        );
        assert_eq!(
            split(V, Width::W8, ByteOrder::Big),
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
    }

    #[test]
    fn assemble_reverses_split() {
        for w in [Width::W1, Width::W2, Width::W4, Width::W8] {
            for order in [ByteOrder::Little, ByteOrder::Big] {
                let bytes = split(V, w, order);
                assert_eq!(assemble(bytes, w, order), V & w.mask());
            }
        }
    }

    #[test]
    fn assemble_ignores_bytes_past_the_width() {
        let bytes = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x11, 0x22];
        assert_eq!(assemble(bytes, Width::W2, ByteOrder::Little), 0xBBAA);
        assert_eq!(assemble(bytes, Width::W2, ByteOrder::Big), 0xAABB);
        assert_eq!(assemble(bytes, Width::W4, ByteOrder::Big), 0xAABB_CCDD);
    }
}
