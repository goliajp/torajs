//! A secret of the key schedule and the two functions that make the
//! schedule's secrets: `HKDF-Expand-Label` and `Derive-Secret` (§7.1).

use core::marker::PhantomData;

use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::hmac::Hmac;

use super::{HashAlgorithm, MAX_HASH_LEN};

/// A secret of `Hash.length` bytes, wiped on drop. `Debug` prints only the
/// type name.
pub struct Secret<H: HashAlgorithm> {
    bytes: [u8; MAX_HASH_LEN],
    hash: PhantomData<H>,
}

impl<H: HashAlgorithm> core::fmt::Debug for Secret<H> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Secret").finish_non_exhaustive()
    }
}

impl<H: HashAlgorithm> Drop for Secret<H> {
    fn drop(&mut self) {
        zeroize(&mut self.bytes);
    }
}

impl<H: HashAlgorithm> Secret<H> {
    /// The secret's `Hash.length` bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..H::OUTPUT_LEN]
    }

    /// `HKDF-Extract(salt, ikm)`. An empty salt is `Hash.length` zero
    /// bytes, which HMAC's key padding gives for free.
    pub(super) fn extract(salt: &[u8], ikm: &[u8]) -> Self {
        let mut prk = Hmac::<H>::mac(salt, ikm);
        let secret = Secret::from_slice(prk.as_ref());
        zeroize(prk.as_mut());
        secret
    }

    fn zeroed() -> Self {
        Secret {
            bytes: [0; MAX_HASH_LEN],
            hash: PhantomData,
        }
    }

    fn from_slice(bytes: &[u8]) -> Self {
        let mut secret = Secret::zeroed();
        secret.bytes[..H::OUTPUT_LEN].copy_from_slice(bytes);
        secret
    }

    /// `HKDF-Expand-Label(Secret, Label, Context, Length)` with
    /// `Length = out.len()`.
    ///
    /// `out` is never longer than `Hash.length` in TLS 1.3, so
    /// `HKDF-Expand` is its first block, `HMAC(Secret, HkdfLabel || 0x01)`.
    pub(super) fn expand_label(&self, label: &[u8], context: &[u8], out: &mut [u8]) {
        debug_assert!(out.len() <= H::OUTPUT_LEN);
        let mut mac = Hmac::<H>::new(self.as_bytes());
        for part in hkdf_label(out.len(), label, context).iter() {
            mac.update(part);
        }
        mac.update(&[1]);
        let mut block = mac.finish();
        out.copy_from_slice(&block.as_ref()[..out.len()]);
        zeroize(block.as_mut());
    }

    /// `HKDF-Expand-Label(., label, context, Hash.length)` as a secret.
    pub(super) fn expand_label_secret(&self, label: &[u8], context: &[u8]) -> Self {
        let mut next = Secret::zeroed();
        self.expand_label(label, context, &mut next.bytes[..H::OUTPUT_LEN]);
        next
    }

    /// `Derive-Secret(., label, transcript_hash)`, where `transcript_hash`
    /// is `Transcript-Hash(Messages)`.
    pub(super) fn derive(&self, label: &[u8], transcript_hash: &[u8]) -> Self {
        self.expand_label_secret(label, transcript_hash)
    }

    /// `HKDF-Extract(Derive-Secret(., "derived", ""), ikm)`: the next of
    /// the early, handshake and master secrets. `self` is wiped.
    pub(super) fn next_stage(self, ikm: &[u8]) -> Self {
        let salt = self.derive(b"derived", H::digest(b"").as_ref());
        Secret::extract(salt.as_bytes(), ikm)
    }
}

/// The `HkdfLabel` structure (§7.1) in pieces, without the buffer a
/// joined copy would need:
///
/// ```text
/// struct {
///     uint16 length = Length;
///     opaque label<7..255> = "tls13 " + Label;
///     opaque context<0..255> = Context;
/// } HkdfLabel;
/// ```
///
/// Labels are this crate's constants and contexts are hashes, so both
/// length prefixes fit in a byte.
pub(super) fn hkdf_label<'a>(len: usize, label: &'a [u8], context: &'a [u8]) -> HkdfLabel<'a> {
    debug_assert!(len <= usize::from(u16::MAX) && label.len() <= 249 && context.len() <= 255);
    HkdfLabel {
        head: [
            (len >> 8) as u8,
            len as u8,
            (PREFIX.len() + label.len()) as u8,
        ],
        label,
        context_len: [context.len() as u8],
        context,
    }
}

const PREFIX: &[u8] = b"tls13 ";

pub(super) struct HkdfLabel<'a> {
    head: [u8; 3],
    label: &'a [u8],
    context_len: [u8; 1],
    context: &'a [u8],
}

impl HkdfLabel<'_> {
    pub(super) fn iter(&self) -> impl Iterator<Item = &[u8]> {
        [
            &self.head[..],
            PREFIX,
            self.label,
            &self.context_len[..],
            self.context,
        ]
        .into_iter()
    }
}
