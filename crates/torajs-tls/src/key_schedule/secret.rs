//! A secret of the key schedule and the two functions that make the
//! schedule's secrets: `HKDF-Expand-Label` and `Derive-Secret` (§7.1).

use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::hmac::Hmac;

use super::HashAlgorithm;

/// A secret of `Hash.length` bytes, wiped on drop. `Debug` prints only the
/// type name.
pub struct Secret<H: HashAlgorithm> {
    bytes: H::Output,
}

impl<H: HashAlgorithm> core::fmt::Debug for Secret<H> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Secret").finish_non_exhaustive()
    }
}

impl<H: HashAlgorithm> Drop for Secret<H> {
    fn drop(&mut self) {
        zeroize(self.bytes.as_mut());
    }
}

impl<H: HashAlgorithm> Secret<H> {
    /// The secret's `Hash.length` bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.as_ref()
    }

    /// `HKDF-Extract(salt, ikm)`. An empty salt is `Hash.length` zero
    /// bytes, which HMAC's key padding gives for free.
    pub(super) fn extract(salt: &[u8], ikm: &[u8]) -> Self {
        Secret {
            bytes: Hmac::<H>::mac(salt, ikm),
        }
    }

    /// `HKDF-Expand-Label(., label, context, Hash.length)`: exactly the
    /// first `HKDF-Expand` block.
    pub(super) fn expand_label_secret(&self, label: &Label, context: Option<&H::Output>) -> Self {
        Secret {
            bytes: self.expand_block(&[0, H::LEN_PREFIX[0]], label, context),
        }
    }

    /// `HKDF-Expand-Label(., label, "", N)` for a key or an IV.
    ///
    /// `N` is at most `Hash.length`, so the output is a prefix of the
    /// first `HKDF-Expand` block. The check is a const block, evaluated
    /// when an instantiation is generated (at codegen), not when the
    /// generic function is type-checked.
    pub(super) fn expand_label<const N: usize>(&self, label: &Label, out: &mut [u8; N]) {
        let length = const {
            assert!(N <= H::OUTPUT_LEN);
            (N as u16).to_be_bytes()
        };
        let mut block = self.expand_block(&length, label, None);
        out.copy_from_slice(&block.as_ref()[..N]);
        zeroize(block.as_mut());
    }

    /// The first `HKDF-Expand` block, `HMAC(Secret, HkdfLabel || 0x01)`.
    fn expand_block(
        &self,
        length: &[u8; 2],
        label: &Label,
        context: Option<&H::Output>,
    ) -> H::Output {
        let mut mac = Hmac::<H>::new(self.as_bytes());
        for part in hkdf_label::<H>(length, label, context) {
            mac.update(part);
        }
        mac.update(&[1]);
        mac.finish()
    }

    /// `Derive-Secret(., label, transcript_hash)`, where `transcript_hash`
    /// is `Transcript-Hash(Messages)`.
    pub(super) fn derive(&self, label: &Label, transcript_hash: &H::Output) -> Self {
        self.expand_label_secret(label, Some(transcript_hash))
    }

    /// `HKDF-Extract(Derive-Secret(., "derived", ""), ikm)`: the next of
    /// the early, handshake and master secrets. `self` is wiped.
    pub(super) fn next_stage(self, ikm: &[u8]) -> Self {
        let salt = self.derive(&labels::DERIVED, &H::digest(b""));
        Secret::extract(salt.as_bytes(), ikm)
    }
}

/// A `Label` of `HKDF-Expand-Label`, with the length of `"tls13 " + Label`
/// checked against `opaque label<7..255>`.
pub(super) struct Label {
    prefixed_len: u8,
    label: &'static [u8],
}

impl Label {
    /// Labels are constants, so the check runs at compile time.
    const fn new(label: &'static [u8]) -> Self {
        let prefixed_len = PREFIX.len() + label.len();
        assert!(!label.is_empty() && prefixed_len <= 255);
        Label {
            prefixed_len: prefixed_len as u8,
            label,
        }
    }
}

/// The labels of RFC 8446 §7.1–§7.3 and §4.4.4.
pub(super) mod labels {
    use super::Label;

    pub(in crate::key_schedule) const DERIVED: Label = Label::new(b"derived");
    pub(in crate::key_schedule) const C_HS_TRAFFIC: Label = Label::new(b"c hs traffic");
    pub(in crate::key_schedule) const S_HS_TRAFFIC: Label = Label::new(b"s hs traffic");
    pub(in crate::key_schedule) const C_AP_TRAFFIC: Label = Label::new(b"c ap traffic");
    pub(in crate::key_schedule) const S_AP_TRAFFIC: Label = Label::new(b"s ap traffic");
    pub(in crate::key_schedule) const EXP_MASTER: Label = Label::new(b"exp master");
    pub(in crate::key_schedule) const RES_MASTER: Label = Label::new(b"res master");
    pub(in crate::key_schedule) const TRAFFIC_UPD: Label = Label::new(b"traffic upd");
    pub(in crate::key_schedule) const KEY: Label = Label::new(b"key");
    pub(in crate::key_schedule) const IV: Label = Label::new(b"iv");
    pub(in crate::key_schedule) const FINISHED: Label = Label::new(b"finished");
    #[cfg(test)]
    pub(in crate::key_schedule) const TEST: Label = Label::new(b"test");
}

pub(super) const PREFIX: &[u8] = b"tls13 ";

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
/// The context is empty or a hash, so its length prefix is 0 or
/// `Hash.length`.
pub(super) fn hkdf_label<'a, H: HashAlgorithm>(
    length: &'a [u8; 2],
    label: &'a Label,
    context: Option<&'a H::Output>,
) -> [&'a [u8]; 6] {
    let (context_len, context): (&[u8], &[u8]) = match context {
        Some(hash) => (H::LEN_PREFIX, hash.as_ref()),
        None => (&[0], &[]),
    };
    [
        length,
        core::slice::from_ref(&label.prefixed_len),
        PREFIX,
        label.label,
        context_len,
        context,
    ]
}
