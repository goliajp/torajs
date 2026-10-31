//! Strict DER for the ECDSA signature value (SEC1 v2 §C.5, RFC 3279
//! §2.2.3):
//!
//! ```text
//! ECDSA-Sig-Value ::= SEQUENCE { r INTEGER, s INTEGER }
//! ```
//!
//! Only the distinguished encoding is accepted (X.690 §10): definite
//! lengths in their shortest form, integers in the fewest bytes, nothing
//! after the sequence. Signatures are public, so the parser branches on
//! them.
#![forbid(unsafe_code)]

const SEQUENCE: u8 = 0x30;
const INTEGER: u8 = 0x02;

/// Splits `der` into the big-endian magnitudes of `r` and `s`, leading
/// zero bytes removed (zero itself comes out empty). Returns `None` for
/// anything other than the DER encoding of two non-negative integers whose
/// magnitudes fit in `len` bytes.
pub(crate) fn decode(der: &[u8], len: usize) -> Option<(&[u8], &[u8])> {
    let (body, rest) = tlv(der, SEQUENCE)?;
    let (r, body) = integer(body, len)?;
    let (s, body) = integer(body, len)?;
    (rest.is_empty() && body.is_empty()).then_some((r, s))
}

/// One tag-length-value element: its value and the bytes after it.
fn tlv(der: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
    let (&t, rest) = der.split_first()?;
    if t != tag {
        return None;
    }
    let (&first, rest) = rest.split_first()?;
    let (n, rest) = match first {
        0..=0x7f => (usize::from(first), rest),
        // one length byte, allowed only where the short form cannot say it
        0x81 => {
            let (&n, rest) = rest.split_first()?;
            if n < 0x80 {
                return None;
            }
            (usize::from(n), rest)
        }
        // 0x80 is the indefinite form; no signature needs two length bytes
        _ => return None,
    };
    (rest.len() >= n).then(|| rest.split_at(n))
}

/// One INTEGER: its magnitude without the sign byte, and the bytes after
/// it.
fn integer(der: &[u8], len: usize) -> Option<(&[u8], &[u8])> {
    let (v, rest) = tlv(der, INTEGER)?;
    let mag = match v {
        [] => return None,
        [b, ..] if *b >= 0x80 => return None,
        // a zero byte is only allowed in front of a byte with its top bit set
        [0, b, ..] if *b < 0x80 => return None,
        [0, mag @ ..] => mag,
        _ => v,
    };
    (mag.len() <= len).then_some((mag, rest))
}

/// Writes the DER encoding of `r` and `s`, big-endian integers of equal
/// length, to the front of `out` and returns its length. The content
/// always fits the short length form: integers of up to 60 bytes.
///
/// # Panics
///
/// Panics if `out` is shorter than `2 + 2 (3 + r.len())` bytes.
pub(crate) fn encode(r: &[u8], s: &[u8], out: &mut [u8]) -> usize {
    let mut at = 2;
    for v in [r, s] {
        at = put_integer(v, out, at);
    }
    out[0] = SEQUENCE;
    out[1] = (at - 2) as u8;
    at
}

/// Writes `v` as an INTEGER at `out[at..]` and returns the end offset.
fn put_integer(v: &[u8], out: &mut [u8], at: usize) -> usize {
    // keep one byte of a zero value
    let skip = v.iter().take_while(|&&b| b == 0).count().min(v.len() - 1);
    let mag = &v[skip..];
    let pad = usize::from(mag[0] >= 0x80);
    out[at] = INTEGER;
    out[at + 1] = (pad + mag.len()) as u8;
    out[at + 2] = 0;
    let start = at + 2 + pad;
    out[start..start + mag.len()].copy_from_slice(mag);
    start + mag.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::unhex;
    use std::format;
    use std::vec;
    use std::vec::Vec;

    fn dec(hex: &str) -> Option<(Vec<u8>, Vec<u8>)> {
        let der = unhex(hex);
        decode(&der, 32).map(|(r, s)| (r.to_vec(), s.to_vec()))
    }

    #[test]
    fn accepts_minimal_encodings() {
        assert_eq!(dec("3006020101020102"), Some((vec![1], vec![2])));
        // zero passes the encoding layer; the range check rejects it
        assert_eq!(dec("3006020100020101"), Some((vec![], vec![1])));
        // a leading zero in front of a set top bit is required
        assert_eq!(dec("30070202008002017f"), Some((vec![0x80], vec![0x7f])));
        let max = format!("3046022100{0}022100{0}", "ff".repeat(32));
        assert_eq!(dec(&max), Some((vec![0xff; 32], vec![0xff; 32])));
    }

    #[test]
    fn rejects_non_der() {
        for (hex, why) in [
            ("", "empty"),
            ("3106020101020101", "SET instead of SEQUENCE"),
            ("3006030101020101", "BIT STRING instead of INTEGER"),
            ("3006020101040101", "OCTET STRING instead of INTEGER"),
            ("308006020101020101", "indefinite length"),
            ("30800201010201010000", "indefinite length with end marker"),
            ("308106020101020101", "long form for a short length"),
            ("30820006020101020101", "two length bytes"),
            ("300702810101020101", "long form integer length"),
            ("300602010102010100", "trailing byte after the sequence"),
            ("3009020101020101020101", "a third integer"),
            ("3007020101020101", "length past the end"),
            ("3005020101020101", "length short of the content"),
            ("3003020101", "s missing"),
            ("3006020180020101", "negative r"),
            ("30060201010201ff", "negative s"),
            ("300702020001020101", "redundant leading zero"),
            ("30080203000080020101", "two leading zeros"),
            ("3005020002010102", "empty integer"),
            ("30", "no length"),
            ("3000", "empty sequence"),
        ] {
            assert_eq!(dec(hex), None, "{why}: {hex}");
        }
        let long = format!("3047022200{}022100{}", "ff".repeat(33), "ff".repeat(32));
        assert_eq!(dec(&long), None, "33-byte magnitude");
    }

    #[test]
    fn encode_round_trips() {
        let cases = [
            ([0u8; 31], 1u8, 0x7fu8),
            ([0u8; 31], 0x80, 0xff),
            ([0x5a; 31], 0x01, 0x80),
        ];
        for (head, r_last, s_first) in cases {
            let mut r = [0u8; 32];
            r[..31].copy_from_slice(&head);
            r[31] = r_last;
            let mut s = [0x11u8; 32];
            s[0] = s_first;
            let mut out = [0u8; 2 + 2 * (3 + 32)];
            let n = encode(&r, &s, &mut out);
            let (dr, ds) = decode(&out[..n], 32).expect("own encoding decodes");
            let strip = |v: &[u8]| {
                v.iter()
                    .skip_while(|&&b| b == 0)
                    .copied()
                    .collect::<Vec<_>>()
            };
            assert_eq!((dr.to_vec(), ds.to_vec()), (strip(&r), strip(&s)));
        }
        let mut out = [0u8; 72];
        let n = encode(&[0; 32], &[0xff; 32], &mut out);
        assert_eq!(&out[..8], &[0x30, 0x26, 0x02, 0x01, 0x00, 0x02, 0x21, 0x00]);
        assert_eq!(n, 2 + 3 + 35);
    }
}
