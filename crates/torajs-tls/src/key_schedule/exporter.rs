//! The exporter of RFC 8446 §7.5, whose label and output length the
//! caller chooses.

use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::hmac::Hmac;

use super::secret::PREFIX;
use super::{HashAlgorithm, MAX_HASH_LEN, Secret};
use crate::error::Error;

/// `TLS-Exporter(label, context, out.len())` under `exporter_master`:
///
/// ```text
/// HKDF-Expand-Label(Derive-Secret(exporter_master_secret, label, ""),
///                   "exporter", Hash(context), out.len())
/// ```
///
/// An absent context is the same as an empty one in TLS 1.3.
///
/// # Errors
///
/// [`Error::InvalidCall`] for an empty label: `"tls13 " + label` fills
/// `HkdfLabel.label`, which is `opaque<7..255>` (RFC 8446 §7.1).
/// [`Error::MessageTooLong`] when `"tls13 " + label` exceeds 255 bytes
/// or `out` exceeds 255 × `Hash.length` bytes (RFC 5869 §2.3).
pub(crate) fn export_keying_material<H: HashAlgorithm>(
    exporter_master: &Secret<H>,
    label: &[u8],
    context: &[u8],
    out: &mut [u8],
) -> Result<(), Error> {
    if label.is_empty() {
        return Err(Error::InvalidCall);
    }
    if PREFIX.len() + label.len() > 255 || out.len() > 255 * H::OUTPUT_LEN {
        return Err(Error::MessageTooLong);
    }
    let mut derived = [0; MAX_HASH_LEN];
    let derived = &mut derived[..H::OUTPUT_LEN];
    expand_label::<H>(
        exporter_master.as_bytes(),
        label,
        H::digest(b"").as_ref(),
        derived,
    );
    expand_label::<H>(derived, b"exporter", H::digest(context).as_ref(), out);
    zeroize(derived);
    Ok(())
}

/// `HKDF-Expand-Label(secret, label, context, out.len())` for a label and
/// a length known only at run time: as many `HKDF-Expand` blocks as `out`
/// needs. The caller has checked both against their length fields.
fn expand_label<H: HashAlgorithm>(secret: &[u8], label: &[u8], context: &[u8], out: &mut [u8]) {
    let length = (out.len() as u16).to_be_bytes();
    let prefixed_len = (PREFIX.len() + label.len()) as u8;
    let context_len = context.len() as u8;
    let mut previous: Option<H::Output> = None;
    for (i, chunk) in out.chunks_mut(H::OUTPUT_LEN).enumerate() {
        let mut mac = Hmac::<H>::new(secret);
        if let Some(t) = &previous {
            mac.update(t.as_ref());
        }
        for part in [
            &length[..],
            &[prefixed_len],
            PREFIX,
            label,
            &[context_len],
            context,
            &[(i + 1) as u8],
        ] {
            mac.update(part);
        }
        let block = mac.finish();
        chunk.copy_from_slice(&block.as_ref()[..chunk.len()]);
        if let Some(mut t) = previous.replace(block) {
            zeroize(t.as_mut());
        }
    }
    if let Some(mut t) = previous {
        zeroize(t.as_mut());
    }
}
