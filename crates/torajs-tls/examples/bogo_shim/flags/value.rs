//! How the values of flags read.

use torajs_tls::SignatureScheme;

use super::Parsed;

pub fn text<'v>(flag: &str, value: &'v [u8]) -> Result<&'v str, Parsed> {
    core::str::from_utf8(value).map_err(|_| Parsed::Malformed(format!("{flag}: not UTF-8")))
}

pub fn int<T: core::str::FromStr>(flag: &str, value: &[u8]) -> Result<T, Parsed> {
    let value = text(flag, value)?;
    value
        .parse()
        .map_err(|_| Parsed::Malformed(format!("{flag} {value}")))
}

/// `-advertise-alpn` is the wire form: each name behind its length byte.
pub fn alpn_list(wire: &[u8]) -> Result<Vec<Vec<u8>>, Parsed> {
    let mut rest = wire;
    let mut list = Vec::new();
    while let Some((&len, tail)) = rest.split_first() {
        let len = usize::from(len);
        if tail.len() < len {
            return Err(Parsed::Malformed(format!("-advertise-alpn {wire:?}")));
        }
        list.push(tail[..len].to_vec());
        rest = &tail[len..];
    }
    Ok(list)
}

/// `-use-client-ca-list`: DER names in hex, separated by commas; `<NULL>`
/// and `<EMPTY>` name none, so no `certificate_authorities` is sent.
pub fn ca_list(value: &[u8]) -> Result<Vec<Vec<u8>>, Parsed> {
    if matches!(value, b"<NULL>" | b"<EMPTY>") {
        return Ok(Vec::new());
    }
    let bad = || {
        let value = String::from_utf8_lossy(value);
        Parsed::Malformed(format!("-use-client-ca-list {value}"))
    };
    let digit = |d: u8| char::from(d).to_digit(16).ok_or_else(bad);
    value
        .split(|&b| b == b',')
        .map(|hex| {
            if hex.is_empty() || hex.len() % 2 != 0 {
                return Err(bad());
            }
            hex.chunks(2)
                .map(|pair| Ok(u8::try_from((digit(pair[0])? << 4) | digit(pair[1])?).unwrap()))
                .collect()
        })
        .collect()
}

/// `-signing-prefs`, in order, without the code points this crate has no
/// value for. Dropping one changes no handshake: every kind of key
/// `SigningKey` reads signs a `CertificateVerify` only with schemes that
/// have a value, so a dropped scheme could never be chosen. A kind of key
/// added later needs values for its schemes first, or dropping them would
/// make the server choose another. A list left with none is
/// unimplemented, as the configuration takes no empty list.
pub fn signing_prefs(codes: &[u16]) -> Result<Vec<SignatureScheme>, Parsed> {
    let prefs: Vec<_> = codes
        .iter()
        .filter_map(|&c| SignatureScheme::from_code(c))
        .collect();
    if prefs.is_empty() && !codes.is_empty() {
        let codes: Vec<String> = codes.iter().map(u16::to_string).collect();
        return Err(Parsed::Unimplemented(format!(
            "-signing-prefs {}",
            codes.join(" ")
        )));
    }
    Ok(prefs)
}
