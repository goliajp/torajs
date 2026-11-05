#![forbid(unsafe_code)]

use core::fmt;

use super::KEY_LEN;

/// An X25519 public key: the u-coordinate of a point, 32 bytes as RFC 7748
/// §5 encodes it. Public data.
///
/// Any 32 bytes are accepted, as RFC 7748 §5 says: the top bit is ignored
/// and values of p or more are reduced when the key is used. A key of low
/// order is caught by [`SecretKey::agree`](super::SecretKey::agree).
///
/// ```
/// use torajs_crypto::x25519::{PublicKey, SecretKey};
///
/// let bob = SecretKey::from_bytes([7; 32]);
/// // a peer's key received from the wire
/// let wire: [u8; 32] = *bob.public_key().as_bytes();
/// let peer = PublicKey::from(wire);
/// assert_eq!(peer, bob.public_key());
///
/// let alice = SecretKey::from_bytes([9; 32]);
/// let shared = alice.agree(&peer)?;
/// assert_eq!(shared.as_bytes(), bob.agree(&alice.public_key())?.as_bytes());
/// # Ok::<(), torajs_crypto::x25519::LowOrderPoint>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PublicKey([u8; KEY_LEN]);

impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PublicKey(")?;
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        f.write_str(")")
    }
}

impl PublicKey {
    /// Wraps 32 bytes as a public key.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        PublicKey(bytes)
    }

    /// The 32 bytes, as they go on the wire.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }
}

impl From<[u8; KEY_LEN]> for PublicKey {
    fn from(bytes: [u8; KEY_LEN]) -> Self {
        Self::from_bytes(bytes)
    }
}

impl AsRef<[u8]> for PublicKey {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}
