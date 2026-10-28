//! Percent-decoded path segment checks shared by `exports` / `imports`
//! targets and file URL paths.

/// Whether a `/`- or `\`-separated path has a `.`, `..` or `node_modules`
/// segment, in any case and with any of their characters percent-encoded
/// (Node's `invalidSegmentRegEx` without the empty-segment branch, which
/// only warns).
pub(crate) fn has_forbidden_segment(path: &str) -> bool {
    path.split(['/', '\\']).any(|seg| {
        let mut buf = [0u8; 12];
        let Some(decoded) = decode_short(seg, &mut buf) else {
            return false;
        };
        decoded == b"." || decoded == b".." || decoded.eq_ignore_ascii_case(b"node_modules")
    })
}

/// Percent-decode `seg` into `buf`; `None` when it decodes to more than
/// `buf` holds (too long to be one of the forbidden names).
fn decode_short<'b>(seg: &str, buf: &'b mut [u8; 12]) -> Option<&'b [u8]> {
    let bytes = seg.as_bytes();
    let (mut i, mut n) = (0, 0);
    while i < bytes.len() {
        let b = match (bytes[i], bytes.get(i + 1..i + 3)) {
            (b'%', Some(&[h, l])) if h.is_ascii_hexdigit() && l.is_ascii_hexdigit() => {
                i += 3;
                hex(h) * 16 + hex(l)
            }
            (b, _) => {
                i += 1;
                b
            }
        };
        *buf.get_mut(n)? = b;
        n += 1;
    }
    Some(&buf[..n])
}

pub(crate) fn hex(d: u8) -> u8 {
    match d {
        b'0'..=b'9' => d - b'0',
        b'a'..=b'f' => d - b'a' + 10,
        _ => d - b'A' + 10,
    }
}
