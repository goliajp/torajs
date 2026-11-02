//! [`Transcript`], the running transcript hash (§4.4.1).

use core::fmt;

use super::HashAlgorithm;

/// `message_hash` (§4): the type of the synthetic message that stands for
/// the first `ClientHello` after a `HelloRetryRequest`.
const MESSAGE_HASH: u8 = 254;

/// The running hash over the handshake messages so far (§4.4.1), from
/// which [`hash`](Self::hash) gives `Transcript-Hash` at any point.
///
/// Messages are fed whole, with their four-byte handshake header and
/// without the record header. The hash is that of the negotiated suite,
/// which a client learns only from the server's reply; a client keeps the
/// first `ClientHello` until then, or encodes it again, since
/// [`ClientHello::encode`](crate::client::ClientHello::encode) gives the
/// same bytes each time.
///
/// ```
/// use torajs_crypto::Digest;
/// use torajs_crypto::sha2::Sha256;
/// use torajs_tls::key_schedule::Transcript;
///
/// let (client_hello, retry, client_hello2) = (b"\x01...", b"\x02...", b"\x01..");
/// let mut t = Transcript::<Sha256>::after_retry(client_hello);
/// t.update(retry);
/// t.update(client_hello2);
///
/// // the same as hashing the synthetic message and the rest by hand
/// let mut synthetic = [254, 0, 0, 32].to_vec();
/// synthetic.extend_from_slice(&Sha256::digest(client_hello));
/// let mut by_hand = Sha256::new().chain(&synthetic).chain(retry);
/// by_hand.update(client_hello2);
/// assert_eq!(t.hash(), by_hand.finish());
/// ```
pub struct Transcript<H: HashAlgorithm> {
    hash: H,
}

impl<H: HashAlgorithm> Transcript<H> {
    /// An empty transcript.
    #[must_use]
    pub fn new() -> Self {
        Transcript { hash: H::new() }
    }

    /// A transcript after a `HelloRetryRequest` (§4.4.1): the first
    /// `ClientHello` replaced by the synthetic `message_hash` message,
    /// `254 || 00 00 || Hash.length || Hash(ClientHello1)`. Feed the
    /// `HelloRetryRequest` and everything after it with
    /// [`update`](Self::update).
    #[must_use]
    pub fn after_retry(client_hello: &[u8]) -> Self {
        let digest = H::digest(client_hello);
        let mut t = Transcript::new();
        t.update(&[MESSAGE_HASH, 0, 0, H::LEN_PREFIX[0]]);
        t.update(digest.as_ref());
        t
    }

    /// Replaces the messages so far, which must be the first
    /// `ClientHello` alone, with the synthetic `message_hash` message, as
    /// [`after_retry`](Self::after_retry) does from the message's bytes.
    pub(crate) fn restart_after_retry(&mut self) {
        let digest = self.hash();
        *self = Transcript::new();
        self.update(&[MESSAGE_HASH, 0, 0, H::LEN_PREFIX[0]]);
        self.update(digest.as_ref());
    }

    /// Adds one handshake message.
    pub fn update(&mut self, message: &[u8]) {
        self.hash.update(message);
    }

    /// `Transcript-Hash` of the messages so far.
    #[must_use]
    pub fn hash(&self) -> H::Output {
        self.hash.clone().finish()
    }
}

impl<H: HashAlgorithm> Default for Transcript<H> {
    fn default() -> Self {
        Transcript::new()
    }
}

impl<H: HashAlgorithm> Clone for Transcript<H> {
    fn clone(&self) -> Self {
        Transcript {
            hash: self.hash.clone(),
        }
    }
}

impl<H: HashAlgorithm> fmt::Debug for Transcript<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transcript").finish_non_exhaustive()
    }
}
