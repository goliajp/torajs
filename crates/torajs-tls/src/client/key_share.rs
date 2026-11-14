//! The client's key shares and the (EC)DHE shared secret (§4.2.8, §7.4).

use core::fmt;

use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::hmac::Hmac;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_crypto::sha2::{Sha256, Sha384};
use torajs_crypto::{p256, p384, x25519};

use crate::error::Error;
use crate::registry::NamedGroup;

/// Length of the seed the P-256 and P-384 keys are derived from.
const SEED_LEN: usize = 32;

/// `info` of the derivation of the P-256 key from the seed; a counter
/// byte follows it.
const P256_INFO: &[u8] = b"torajs-tls client p256 key share";

/// `info` of the derivation of the P-384 key from the seed; a counter
/// byte follows it.
const P384_INFO: &[u8] = b"torajs-tls client p384 key share";

/// The longest public value of a share: an uncompressed P-384 point.
const MAX_PUBLIC_LEN: usize = p384::UNCOMPRESSED_LEN;

/// The longest shared secret: a P-384 x-coordinate.
const MAX_SHARED_LEN: usize = p384::ELEMENT_LEN;

/// The (EC)DHE shared secret of the handshake (§7.4): 32 bytes for
/// X25519 and P-256, 48 for P-384, the input to
/// [`EarlySecret::into_handshake_secret`](crate::key_schedule::EarlySecret::into_handshake_secret).
/// Wiped on drop; `Debug` prints only the type.
///
/// ```
/// # use torajs_crypto::rand::{EntropyError, EntropySource};
/// use torajs_crypto::sha2::Sha256;
/// use torajs_tls::Error;
/// # use torajs_tls::client::{ClientConfig, ClientHello, DnsName, ServerHelloMessage};
/// use torajs_tls::key_schedule::EarlySecret;
///
/// # struct Os;
/// # impl EntropySource for Os {
/// #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
/// #         buf.fill(0x42);
/// #         Ok(())
/// #     }
/// # }
/// # let config = ClientConfig::new()
/// #     .with_server_name(DnsName::new("example.com")?)
/// #     .with_middlebox_compatibility(false);
/// # let hello = ClientHello::new(config, &mut Os)?;
/// # // a ServerHello for TLS_AES_128_GCM_SHA256 with an X25519 key share
/// # let mut message = vec![2, 0, 0, 0, 0x03, 0x03];
/// # message.extend_from_slice(&[0x5a; 32]); // random
/// # message.extend_from_slice(&[0, 0x13, 0x01, 0]); // no session id, suite, compression
/// # let exts = [0, 0x2b, 0, 2, 0x03, 0x04, 0, 0x33, 0, 36, 0, 0x1d, 0, 32];
/// # message.extend_from_slice(&[0, (exts.len() + 32) as u8]);
/// # message.extend_from_slice(&exts);
/// # message.extend_from_slice(&[9; 32]); // the server's X25519 public key
/// # message[3] = (message.len() - 4) as u8;
/// # let ServerHelloMessage::ServerHello(server_hello) = ServerHelloMessage::parse(&message)? else {
/// #     return Err(Error::UnexpectedMessage);
/// # };
/// #
/// let shared = hello.agree(&server_hello)?;
/// // the input keying material of the handshake secret (§7.1)
/// let handshake = EarlySecret::<Sha256>::new().into_handshake_secret(shared.as_bytes());
/// assert_eq!(handshake.as_bytes().len(), 32);
/// # Ok::<(), Error>(())
/// ```
pub struct SharedSecret {
    bytes: [u8; MAX_SHARED_LEN],
    len: usize,
}

impl SharedSecret {
    pub(crate) fn new(secret: &[u8]) -> Self {
        let mut bytes = [0; MAX_SHARED_LEN];
        bytes[..secret.len()].copy_from_slice(secret);
        SharedSecret {
            bytes,
            len: secret.len(),
        }
    }

    /// The secret's bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8] {
        self.bytes.split_at(self.len).0
    }
}

impl fmt::Debug for SharedSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SharedSecret").finish_non_exhaustive()
    }
}

impl Drop for SharedSecret {
    fn drop(&mut self) {
        zeroize(&mut self.bytes);
    }
}

/// The private keys drawn for one connection: the X25519 key, with its
/// public key, and the seed the P-256 and P-384 keys are derived from
/// when the configuration or a `HelloRetryRequest` asks for a share in
/// those groups.
///
/// Drawing the seed up front keeps every use of the entropy source in
/// [`ClientHello::new`](super::ClientHello::new); deriving a key from it
/// only when a share in its group is sent saves the scalar
/// multiplication otherwise.
pub(super) struct KeyShares {
    x25519: x25519::SecretKey,
    x25519_public: x25519::PublicKey,
    seed: [u8; SEED_LEN],
}

impl Drop for KeyShares {
    fn drop(&mut self) {
        zeroize(&mut self.seed);
    }
}

/// The private key of a share in a NIST curve group; an X25519 share
/// uses the key of [`KeyShares`].
enum EcKey {
    P256(p256::SecretKey),
    P384(p384::SecretKey),
}

/// One `KeyShareEntry` the client sends (§4.2.8): its group, its public
/// value, and the private key when the group is a NIST curve.
pub(super) struct Share {
    group: NamedGroup,
    ec: Option<EcKey>,
    public: [u8; MAX_PUBLIC_LEN],
    len: usize,
}

impl Share {
    fn new(group: NamedGroup, ec: Option<EcKey>, public: &[u8]) -> Self {
        let mut bytes = [0; MAX_PUBLIC_LEN];
        bytes[..public.len()].copy_from_slice(public);
        Share {
            group,
            ec,
            public: bytes,
            len: public.len(),
        }
    }

    pub(super) const fn group(&self) -> NamedGroup {
        self.group
    }

    /// The `key_exchange` field: the X25519 public key or the
    /// uncompressed point (§4.2.8.2).
    pub(super) fn public(&self) -> &[u8] {
        &self.public[..self.len]
    }
}

impl KeyShares {
    /// Draws the X25519 key, then the seed.
    pub(super) fn generate(entropy: &mut impl EntropySource) -> Result<Self, EntropyError> {
        let x25519 = x25519::SecretKey::generate(entropy)?;
        let mut shares = KeyShares {
            x25519_public: x25519.public_key(),
            x25519,
            seed: [0; SEED_LEN],
        };
        entropy.fill(&mut shares.seed)?;
        Ok(shares)
    }

    pub(super) const fn x25519_public(&self) -> &[u8; x25519::KEY_LEN] {
        self.x25519_public.as_bytes()
    }

    /// The share in `group`. A P-256 or P-384 key is derived from the
    /// seed here, the same key each time.
    pub(super) fn share(&self, group: NamedGroup) -> Share {
        match group {
            NamedGroup::X25519 => Share::new(group, None, self.x25519_public()),
            NamedGroup::Secp256r1 => {
                let key = self.p256_key();
                let public = key.public_key().to_sec1_uncompressed();
                Share::new(group, Some(EcKey::P256(key)), &public)
            }
            NamedGroup::Secp384r1 => {
                let key = self.p384_key();
                let public = key.public_key().to_sec1_uncompressed();
                Share::new(group, Some(EcKey::P384(key)), &public)
            }
        }
    }

    /// The P-256 private key: the first candidate
    /// `HKDF-Expand(HKDF-Extract(salt = "", IKM = seed), P256_INFO || i, 32)`,
    /// for `i` = 0, 1, ..., over SHA-256, that is a scalar in `[1, n - 1]`
    /// read big-endian. A candidate fails with probability below 2^-32.
    fn p256_key(&self) -> p256::SecretKey {
        let mut prk = Hmac::<Sha256>::mac(&[], &self.seed);
        let mut counter = 0u8;
        let key = loop {
            // one block of HKDF-Expand: T(1) = HMAC(PRK, info || 0x01)
            let mut candidate = Hmac::<Sha256>::new(&prk)
                .chain(P256_INFO)
                .chain(&[counter, 1])
                .finish();
            let key = p256::SecretKey::from_bytes(&candidate);
            zeroize(&mut candidate);
            if let Ok(key) = key {
                break key;
            }
            // each candidate is out of range with probability below 2^-32,
            // so the counter wraps only after 256 failures in a row (below
            // 2^-8192); candidates would then repeat, which costs time but
            // never yields a key outside [1, n - 1]
            counter = counter.wrapping_add(1);
        };
        zeroize(&mut prk);
        key
    }

    /// The P-384 private key, derived as the P-256 one but over SHA-384,
    /// whose 48-byte blocks are as long as a P-384 scalar, with
    /// [`P384_INFO`]. A candidate fails with probability below 2^-189.
    fn p384_key(&self) -> p384::SecretKey {
        let mut prk = Hmac::<Sha384>::mac(&[], &self.seed);
        let mut counter = 0u8;
        let key = loop {
            let mut candidate = Hmac::<Sha384>::new(&prk)
                .chain(P384_INFO)
                .chain(&[counter, 1])
                .finish();
            let key = p384::SecretKey::from_bytes(&candidate);
            zeroize(&mut candidate);
            if let Ok(key) = key {
                break key;
            }
            counter = counter.wrapping_add(1);
        };
        zeroize(&mut prk);
        key
    }

    /// The shared secret of `share` with the server's public value
    /// (§7.4.2): an X25519 value of 32 bytes that is not of low order, or
    /// an uncompressed point on the share's curve (§4.2.8.2); otherwise
    /// `illegal_parameter`.
    pub(super) fn agree(&self, share: &Share, peer: &[u8]) -> Result<SharedSecret, Error> {
        match &share.ec {
            None => {
                let peer: [u8; x25519::KEY_LEN] =
                    peer.try_into().map_err(|_| Error::IllegalParameter)?;
                let shared = self
                    .x25519
                    .agree(&x25519::PublicKey::from(peer))
                    .map_err(|_| Error::IllegalParameter)?;
                Ok(SharedSecret::new(shared.as_bytes()))
            }
            Some(EcKey::P256(key)) => {
                if peer.len() != p256::UNCOMPRESSED_LEN || peer.first() != Some(&4) {
                    return Err(Error::IllegalParameter);
                }
                let peer = p256::PublicKey::from_sec1(peer).map_err(|_| Error::IllegalParameter)?;
                Ok(SharedSecret::new(key.agree(&peer).as_bytes()))
            }
            Some(EcKey::P384(key)) => {
                if peer.len() != p384::UNCOMPRESSED_LEN || peer.first() != Some(&4) {
                    return Err(Error::IllegalParameter);
                }
                let peer = p384::PublicKey::from_sec1(peer).map_err(|_| Error::IllegalParameter)?;
                Ok(SharedSecret::new(key.agree(&peer).as_bytes()))
            }
        }
    }
}
