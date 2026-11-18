//! What a server chooses from a `ClientHello`: the cipher suite, the
//! group of the key exchange, the credential and its signature scheme,
//! and the ALPN protocol (§4.1.1, RFC 7301 §3.2).

use super::client_hello::ClientHello;
use super::{Credential, ServerConfig};
use crate::cipher_suite::CipherSuite;
use crate::error::Error;
use crate::registry::{NamedGroup, SignatureScheme};

/// The group of the key exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyChoice<'m> {
    /// The client sent a share in this group: its key.
    Share(NamedGroup, &'m [u8]),
    /// The client sent no share in a group the server accepts, but
    /// supports this one: a `HelloRetryRequest` asks for it.
    Retry(NamedGroup),
}

/// The server's most preferred suite that the client offers.
pub(super) fn suite(
    config: &ServerConfig<'_>,
    hello: &ClientHello<'_>,
) -> Result<CipherSuite, Error> {
    config
        .cipher_suites()
        .iter()
        .copied()
        .find(|s| hello.offers_suite(s.code()))
        .ok_or(Error::HandshakeFailure)
}

/// The server's first credential that has a signing scheme its key signs
/// with and the client accepts, by its index, with the credential's most
/// preferred such scheme (§4.4.2.2). The ECDSA schemes name their curve
/// (§4.2.3), so `supported_groups` takes no part.
pub(super) fn credential<'c>(
    config: &ServerConfig<'c>,
    hello: &ClientHello<'_>,
) -> Result<(usize, Credential<'c>, SignatureScheme), Error> {
    config
        .credentials()
        .enumerate()
        .find_map(|(i, c)| {
            c.scheme(|s| hello.accepts_scheme(s.code()))
                .map(|s| (i, *c, s))
        })
        .ok_or(Error::HandshakeFailure)
}

/// The server's most preferred protocol that the client lists, as the
/// configuration holds it; `None` when either side has none.
pub(super) fn alpn<'c>(
    config: &ServerConfig<'c>,
    hello: &ClientHello<'_>,
) -> Result<Option<&'c [u8]>, Error> {
    if config.alpn().is_empty() {
        return Ok(None);
    }
    let Some(offered) = hello.alpn() else {
        return Ok(None);
    };
    let mut best: Option<(usize, &'c [u8])> = None;
    for name in offered {
        if let Some(rank) = config.alpn().iter().position(|p| *p == name)
            && best.is_none_or(|(r, _)| rank < r)
        {
            best = Some((rank, config.alpn()[rank]));
        }
    }
    best.map(|(_, p)| Some(p))
        .ok_or(Error::NoApplicationProtocol)
}

/// The server's most preferred group in which the client sent a share;
/// else its most preferred group the client supports, for a
/// `HelloRetryRequest`.
pub(super) fn key<'m>(
    config: &ServerConfig<'_>,
    hello: &ClientHello<'m>,
) -> Result<KeyChoice<'m>, Error> {
    let groups = config.groups().iter().copied();
    if let Some((group, key)) = groups
        .clone()
        .find_map(|g| hello.key_share(g).map(|k| (g, k)))
    {
        return Ok(KeyChoice::Share(group, key));
    }
    groups
        .clone()
        .find(|g| hello.supports_group(g.code()))
        .map(KeyChoice::Retry)
        .ok_or(Error::HandshakeFailure)
}
