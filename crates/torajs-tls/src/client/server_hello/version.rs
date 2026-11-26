//! Which version a server's hello answers with, told before the message
//! is parsed for that version.

use super::{Fields, HRR_RANDOM};
use crate::client::ext;
use crate::codec::Reader;

/// The version a `server_hello` message answers with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Offered {
    /// `supported_versions` is present: a TLS 1.3 `ServerHello` or a
    /// `HelloRetryRequest`, whatever it names there.
    Tls13,
    /// No `supported_versions`, and not the `Random` of a
    /// `HelloRetryRequest`: TLS 1.2 or earlier.
    Tls12,
}

/// Looks at the extensions of a `server_hello` message only; `None`
/// when the message does not parse, so that the TLS 1.3 reader reports
/// why.
pub(crate) fn sniff(message: &[u8]) -> Option<Offered> {
    let fields = Fields::read(message).ok()?;
    if *fields.random == HRR_RANDOM {
        return Some(Offered::Tls13);
    }
    let mut r = Reader::new(fields.extensions);
    while !r.is_empty() {
        let extension_type = r.read_u16().ok()?;
        r.read_u16_prefixed().ok()?;
        if extension_type == ext::SUPPORTED_VERSIONS {
            return Some(Offered::Tls13);
        }
    }
    Some(Offered::Tls12)
}
