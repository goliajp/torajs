//! How the values of flags read.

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
