//! Little-endian field writers: the one place a host-order integer
//! becomes on-disk Mach-O bytes.

use alloc::vec::Vec;

pub(crate) fn u32_le(buf: &mut Vec<u8>, value: u32) {
    buf.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn u64_le(buf: &mut Vec<u8>, value: u64) {
    buf.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn u32_le_canonical_byte_order() {
        let mut buf = Vec::new();
        u32_le(&mut buf, 0xFEED_FACF);
        assert_eq!(buf, [0xCF, 0xFA, 0xED, 0xFE]);
    }

    #[test]
    fn u64_le_canonical_byte_order() {
        let mut buf = Vec::new();
        u64_le(&mut buf, 0x0123_4567_89AB_CDEF);
        assert_eq!(buf, [0xEF, 0xCD, 0xAB, 0x89, 0x67, 0x45, 0x23, 0x01]);
    }
}
