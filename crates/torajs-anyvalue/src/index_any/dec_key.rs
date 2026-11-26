/// Stack decimal formatter for the ToPropertyKey stringification
/// (in-house — metal-level crates take no external deps). Fills the
/// 20-byte buffer backward; answers `(start, len)` into it. 20 bytes
/// covers i64::MIN (`-9223372036854775808`).
pub(crate) fn i64_dec(buf: &mut [u8; 20], v: i64) -> (usize, usize) {
    let neg = v < 0;
    // Two's-complement magnitude — safe for i64::MIN.
    let mut m = (v as i128).unsigned_abs() as u64;
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (m % 10) as u8;
        m /= 10;
        if m == 0 {
            break;
        }
    }
    if neg {
        i -= 1;
        buf[i] = b'-';
    }
    (i, buf.len() - i)
}
