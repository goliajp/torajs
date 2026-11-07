//! Little-endian field access on a record already known to be long
//! enough: every caller checks the slice against the record size first.

pub(crate) fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

pub(crate) fn u64_at(b: &[u8], at: usize) -> u64 {
    let mut w = [0u8; 8];
    w.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(w)
}

pub(crate) fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}

/// The bytes of `b` before its first NUL, or `None` when there is none.
pub(crate) fn until_nul(b: &[u8]) -> Option<&[u8]> {
    b.iter().position(|&c| c == 0).map(|n| &b[..n])
}

/// The ASCII decimal number in `b`, or `None` when `b` is empty, holds
/// anything but digits, or overflows `u32`.
pub(crate) fn decimal(b: &[u8]) -> Option<u32> {
    if b.is_empty() {
        return None;
    }
    let mut n: u32 = 0;
    for &c in b {
        if !c.is_ascii_digit() {
            return None;
        }
        n = n.checked_mul(10)?.checked_add(u32::from(c - b'0'))?;
    }
    Some(n)
}

/// Write `n` in ASCII decimal at the start of `out`, returning the
/// number of digits, or `None` when `out` is too short.
pub(crate) fn put_decimal(out: &mut [u8], mut n: u32) -> Option<usize> {
    let mut digits = [0u8; 10];
    let mut len = 0;
    loop {
        digits[len] = b'0' + (n % 10) as u8;
        len += 1;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    let dst = out.get_mut(..len)?;
    for (d, s) in dst.iter_mut().zip(digits[..len].iter().rev()) {
        *d = *s;
    }
    Some(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_round_trips() {
        let mut b = [0u8; 10];
        for n in [0, 7, 10, 4096, u32::MAX] {
            let len = put_decimal(&mut b, n).unwrap();
            assert_eq!(decimal(&b[..len]), Some(n));
        }
        assert_eq!(put_decimal(&mut b[..2], 123), None);
        assert_eq!(decimal(b""), None);
        assert_eq!(decimal(b"12 "), None);
        assert_eq!(decimal(b"4294967296"), None);
    }
}
