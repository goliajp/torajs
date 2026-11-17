//! The blocks of one label in a PEM file (RFC 7468), as DER.

/// Every block labelled `label` (`CERTIFICATE`, `PRIVATE KEY`), in file
/// order, when `bytes` is PEM; the bytes themselves, as one DER value,
/// when they hold no PEM block at all. A PEM file without a block of
/// that label gives none.
pub fn decode(bytes: &[u8], label: &str) -> Result<Vec<Vec<u8>>, String> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Ok(vec![bytes.to_vec()]);
    };
    if !text.contains("-----BEGIN ") {
        return Ok(vec![bytes.to_vec()]);
    }
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let mut blocks = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(&begin) {
        let body = &rest[start + begin.len()..];
        let stop = body
            .find(&end)
            .ok_or_else(|| format!("PEM {label} block without its END line"))?;
        blocks.push(base64_decode(&body[..stop])?);
        rest = &body[stop + end.len()..];
    }
    Ok(blocks)
}

/// Standard base64 with padding; whitespace is skipped.
fn base64_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut acc, mut bits, mut pad) = (0u32, 0u32, 0usize);
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                pad += 1;
                continue;
            }
            _ => return Err(format!("byte {c:#04x} is not base64")),
        };
        if pad > 0 {
            return Err("base64 data after padding".into());
        }
        acc = (acc << 6 | u32::from(v)) & 0xffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    if pad > 2 || bits >= 6 {
        return Err("truncated base64".into());
    }
    Ok(out)
}
