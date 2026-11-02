//! The first `CERTIFICATE` block of a PEM file (RFC 7468), as DER.

/// `bytes` as DER: the first `CERTIFICATE` block when the file is PEM,
/// the bytes themselves otherwise.
pub fn certificate_der(bytes: &[u8]) -> Result<Vec<u8>, String> {
    const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
    const END: &str = "-----END CERTIFICATE-----";
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Ok(bytes.to_vec());
    };
    let Some(start) = text.find(BEGIN) else {
        return Ok(bytes.to_vec());
    };
    let body = &text[start + BEGIN.len()..];
    let end = body.find(END).ok_or("PEM block without its END line")?;
    base64_decode(&body[..end])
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
