//! [`ClientHello`], the first message of the handshake (§4.1.2).

use core::fmt;

use torajs_crypto::rand::EntropySource;
use torajs_crypto::x25519;

use super::key_share::{KeyShares, Share};
use super::{ClientConfig, MAX_RECORD_SIZE_LIMIT, RANDOM_LEN, TLS12, TLS13, ext};
use crate::cipher_suite::CipherSuite;
use crate::codec::Writer;
use crate::error::Error;
use crate::record::{ContentType, HEADER_LEN, MAX_PLAINTEXT_LEN, RecordHeader};

mod reply;

/// `client_hello` (§4).
const CLIENT_HELLO: u8 = 1;
/// `legacy_record_version` of the record carrying an initial
/// `ClientHello` (§5.1).
const TLS10: u16 = 0x0301;

/// A client's `ClientHello`: the configuration and the random values
/// drawn for it, the `Random`, the `legacy_session_id`, the X25519
/// private key, and the seed of the P-256 and P-384 keys; the one key
/// share offered is in the first group of the configuration.
///
/// The random values are drawn once, when the value is made, so encoding
/// it again gives the same bytes. The private keys and the seed are wiped
/// on drop, and `Debug` prints only the configuration.
///
/// The message offers TLS 1.3 alone, the configured groups with a key
/// share in the first, and no pre-shared key. Its extensions come in this
/// order: `server_name` (when the configuration has a name),
/// `supported_groups`, `key_share`, `supported_versions`,
/// `signature_algorithms`, `cookie` (in a second `ClientHello` that
/// echoes one), `record_size_limit` (RFC 8449, 2^14 + 1: the client takes
/// records of any size), and `application_layer_protocol_negotiation`
/// (when it has protocols). The server's reply is checked and answered by
/// [`retry`](Self::retry) and [`agree`](Self::agree).
///
/// ```
/// use torajs_crypto::rand::{EntropyError, EntropySource};
/// use torajs_tls::client::{ClientConfig, ClientHello, DnsName};
/// use torajs_tls::record::HEADER_LEN;
///
/// # struct Os;
/// # impl EntropySource for Os {
/// #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
/// #         buf.fill(0x42);
/// #         Ok(())
/// #     }
/// # }
/// let config = ClientConfig::new().with_server_name(DnsName::new("example.com")?);
/// let hello = ClientHello::new(config, &mut Os)?;
/// let mut out = [0u8; 512];
/// let len = hello.encode_record(&mut out)?;
/// assert_eq!(out[..3], [0x16, 0x03, 0x01]);
/// // the handshake message, for the transcript hash
/// let message = &out[HEADER_LEN..len];
/// assert_eq!(message[0], 1);
/// # Ok::<(), torajs_tls::Error>(())
/// ```
pub struct ClientHello<'a> {
    config: ClientConfig<'a>,
    random: [u8; RANDOM_LEN],
    session_id: [u8; RANDOM_LEN],
    shares: KeyShares,
    /// The key share of the first `ClientHello`.
    first: Share,
    retry: Option<Retry>,
}

/// What a `HelloRetryRequest` settled (§4.1.4).
struct Retry {
    cipher_suite: CipherSuite,
    /// The key share of the second `ClientHello`, when the server asked
    /// for a group other than the first share's.
    share: Option<Share>,
}

/// What the second `ClientHello` changes (§4.1.2): its key share, when
/// the server asked for another group, and the cookie it echoes.
struct Changes<'s, 'c> {
    share: Option<&'s Share>,
    cookie: Option<&'c [u8]>,
}

// `random` and `session_id` go out in the clear, so they are not wiped;
// the key shares wipe themselves
impl fmt::Debug for ClientHello<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientHello")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl<'a> ClientHello<'a> {
    /// Draws the `Random`, then the `legacy_session_id` when the
    /// middlebox compatibility mode is on, then the X25519 private key,
    /// then the 32-byte seed of the P-256 and P-384 keys, from `entropy`,
    /// in that order. The X25519 public key and the key share of the
    /// first group are computed here, once.
    ///
    /// # Errors
    ///
    /// [`Error::EntropyFailed`] when `entropy` fails.
    pub fn new(config: ClientConfig<'a>, entropy: &mut impl EntropySource) -> Result<Self, Error> {
        let mut random = [0; RANDOM_LEN];
        let mut session_id = [0; RANDOM_LEN];
        let drawn = entropy.fill(&mut random).and_then(|()| {
            if config.middlebox_compatibility() {
                entropy.fill(&mut session_id)?;
            }
            KeyShares::generate(entropy)
        });
        let shares = drawn.map_err(|_| Error::EntropyFailed)?;
        // a configuration's group list is never empty
        let first = shares.share(config.groups()[0]);
        Ok(ClientHello {
            config,
            random,
            session_id,
            shares,
            first,
            retry: None,
        })
    }

    /// The configuration the message is made from.
    #[must_use]
    pub const fn config(&self) -> &ClientConfig<'a> {
        &self.config
    }

    /// The client's `Random`.
    #[must_use]
    pub const fn random(&self) -> &[u8; RANDOM_LEN] {
        &self.random
    }

    /// The `legacy_session_id`: 32 random bytes in the middlebox
    /// compatibility mode, empty otherwise. A server echoes it in its
    /// `ServerHello` (§4.1.3).
    #[must_use]
    pub fn legacy_session_id(&self) -> &[u8] {
        if self.config.middlebox_compatibility() {
            &self.session_id
        } else {
            &[]
        }
    }

    /// The public key of the X25519 key share.
    #[must_use]
    pub const fn x25519_public_key(&self) -> [u8; x25519::KEY_LEN] {
        *self.shares.x25519_public()
    }

    /// Whether [`retry`](Self::retry) took a `HelloRetryRequest`.
    pub(super) const fn is_retried(&self) -> bool {
        self.retry.is_some()
    }

    /// Writes the first `ClientHello` as a handshake message (`Handshake`
    /// carrying the `ClientHello`, §4) at the start of `out` and returns
    /// its length. These are the bytes the transcript hash covers. The
    /// message is the same after [`retry`](Self::retry), which writes the
    /// second one itself.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] when the message does not fit in `out`;
    /// [`Error::MessageTooLong`] when the extensions exceed their
    /// two-byte length prefix. `out` may be partly written then.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, Error> {
        self.encode_message(None, out)
    }

    /// Writes the first `ClientHello` as an unprotected handshake record,
    /// with record version 0x0301 as §5.1 allows for an initial
    /// `ClientHello`, and returns the record's length. The message itself
    /// is `out[HEADER_LEN..len]`.
    ///
    /// # Errors
    ///
    /// As [`encode`](Self::encode); [`Error::MessageTooLong`] also when
    /// the message is longer than one record holds (2^14 bytes).
    pub fn encode_record(&self, out: &mut [u8]) -> Result<usize, Error> {
        let (head, rest) = out
            .split_first_chunk_mut::<HEADER_LEN>()
            .ok_or(Error::BufferTooSmall)?;
        let len = self.encode(rest)?;
        if len > MAX_PLAINTEXT_LEN {
            return Err(Error::MessageTooLong);
        }
        *head = RecordHeader::new(ContentType::Handshake, len)?
            .with_legacy_version(TLS10)
            .encode();
        Ok(HEADER_LEN + len)
    }

    fn encode_message(
        &self,
        changes: Option<&Changes<'_, '_>>,
        out: &mut [u8],
    ) -> Result<usize, Error> {
        let mut w = Writer::new(out);
        w.put_u8(CLIENT_HELLO)?;
        w.put_u24_prefixed(|w| self.body(w, changes))?;
        Ok(w.len())
    }

    fn body(&self, w: &mut Writer<'_>, changes: Option<&Changes<'_, '_>>) -> Result<(), Error> {
        w.put_u16(TLS12)?;
        w.put_bytes(&self.random)?;
        w.put_u8_prefixed(|w| w.put_bytes(self.legacy_session_id()))?;
        w.put_u16_prefixed(|w| {
            self.config
                .cipher_suites()
                .iter()
                .try_for_each(|s| w.put_u16(s.code()))
        })?;
        // legacy_compression_methods: only "null"
        w.put_u8_prefixed(|w| w.put_u8(0))?;
        w.put_u16_prefixed(|w| self.extensions(w, changes))
    }

    fn extensions(
        &self,
        w: &mut Writer<'_>,
        changes: Option<&Changes<'_, '_>>,
    ) -> Result<(), Error> {
        if let Some(name) = self.config.server_name() {
            extension(w, ext::SERVER_NAME, |w| {
                // ServerNameList with one HostName (RFC 6066 §3)
                w.put_u16_prefixed(|w| {
                    w.put_u8(0)?;
                    w.put_u16_prefixed(|w| w.put_bytes(name.as_str().as_bytes()))
                })
            })?;
        }
        extension(w, ext::SUPPORTED_GROUPS, |w| {
            w.put_u16_prefixed(|w| {
                self.config
                    .groups()
                    .iter()
                    .try_for_each(|g| w.put_u16(g.code()))
            })
        })?;
        let share = changes.and_then(|c| c.share).unwrap_or(&self.first);
        extension(w, ext::KEY_SHARE, |w| {
            w.put_u16_prefixed(|w| {
                w.put_u16(share.group().code())?;
                w.put_u16_prefixed(|w| w.put_bytes(share.public()))
            })
        })?;
        extension(w, ext::SUPPORTED_VERSIONS, |w| {
            w.put_u8_prefixed(|w| w.put_u16(TLS13))
        })?;
        extension(w, ext::SIGNATURE_ALGORITHMS, |w| {
            w.put_u16_prefixed(|w| {
                self.config
                    .signature_schemes()
                    .iter()
                    .try_for_each(|s| w.put_u16(s.code()))
            })
        })?;
        if let Some(cookie) = changes.and_then(|c| c.cookie) {
            extension(w, ext::COOKIE, |w| {
                w.put_u16_prefixed(|w| w.put_bytes(cookie))
            })?;
        }
        extension(w, ext::RECORD_SIZE_LIMIT, |w| {
            w.put_u16(MAX_RECORD_SIZE_LIMIT)
        })?;
        if !self.config.alpn().is_empty() {
            extension(w, ext::ALPN, |w| {
                w.put_u16_prefixed(|w| {
                    self.config
                        .alpn()
                        .iter()
                        .try_for_each(|p| w.put_u8_prefixed(|w| w.put_bytes(p)))
                })
            })?;
        }
        Ok(())
    }
}

/// One `Extension`: its type and its data behind a two-byte length.
fn extension(
    w: &mut Writer<'_>,
    extension_type: u16,
    data: impl FnOnce(&mut Writer<'_>) -> Result<(), Error>,
) -> Result<(), Error> {
    w.put_u16(extension_type)?;
    w.put_u16_prefixed(data)
}
