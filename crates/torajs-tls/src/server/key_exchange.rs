//! The server's side of the (EC)DHE exchange (§4.2.8, §7.4).

use torajs_crypto::{p256, p384, x25519};

use crate::client::SharedSecret;
use crate::conn::rng::Drbg;
use crate::error::Error;
use crate::registry::NamedGroup;

/// Longest public key of a share: an uncompressed P-384 point.
const MAX_PUBLIC_LEN: usize = p384::UNCOMPRESSED_LEN;

/// The server's public key for its `key_share`.
pub(super) struct PublicShare {
    bytes: [u8; MAX_PUBLIC_LEN],
    len: usize,
}

impl PublicShare {
    fn new(public: &[u8]) -> Self {
        let mut bytes = [0; MAX_PUBLIC_LEN];
        bytes[..public.len()].copy_from_slice(public);
        PublicShare {
            bytes,
            len: public.len(),
        }
    }

    pub(super) fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// Makes a key in `group` from `rng`, and agrees with the client's
/// `peer` key. A peer key that is not a valid point of the group, in the
/// uncompressed form TLS 1.3 requires for the NIST curves, or an X25519
/// key that gives the all-zero secret, is an `illegal_parameter`
/// (§4.2.8.1, §4.2.8.2, §7.4.2).
pub(super) fn agree(
    group: NamedGroup,
    peer: &[u8],
    rng: &mut Drbg,
) -> Result<(PublicShare, SharedSecret), Error> {
    let bad = |_| Error::IllegalParameter;
    match group {
        NamedGroup::X25519 => {
            let peer: [u8; x25519::KEY_LEN] = peer.try_into().map_err(bad)?;
            let key = x25519::SecretKey::generate(rng).map_err(|_| Error::EntropyFailed)?;
            let shared = key
                .agree(&x25519::PublicKey::from(peer))
                .map_err(|_| Error::IllegalParameter)?;
            Ok((
                PublicShare::new(key.public_key().as_bytes()),
                SharedSecret::new(shared.as_bytes()),
            ))
        }
        NamedGroup::Secp256r1 => {
            if peer.len() != p256::UNCOMPRESSED_LEN || peer.first() != Some(&4) {
                return Err(Error::IllegalParameter);
            }
            let peer = p256::PublicKey::from_sec1(peer).map_err(|_| Error::IllegalParameter)?;
            let key = p256::SecretKey::generate(rng).map_err(|_| Error::EntropyFailed)?;
            Ok((
                PublicShare::new(&key.public_key().to_sec1_uncompressed()),
                SharedSecret::new(key.agree(&peer).as_bytes()),
            ))
        }
        NamedGroup::Secp384r1 => {
            if peer.len() != p384::UNCOMPRESSED_LEN || peer.first() != Some(&4) {
                return Err(Error::IllegalParameter);
            }
            let peer = p384::PublicKey::from_sec1(peer).map_err(|_| Error::IllegalParameter)?;
            let key = p384::SecretKey::generate(rng).map_err(|_| Error::EntropyFailed)?;
            Ok((
                PublicShare::new(&key.public_key().to_sec1_uncompressed()),
                SharedSecret::new(key.agree(&peer).as_bytes()),
            ))
        }
    }
}
