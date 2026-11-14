//! RSASSA-PKCS1-v1_5 verification (RFC 8017 §8.2.2): the encoded message
//! is rebuilt from the digest and compared whole, as the RFC's step 4
//! prescribes, rather than parsed out of the signature.
#![forbid(unsafe_code)]

use super::{InvalidSignature, MAX_MODULUS_BITS, PublicKey};
use crate::Digest;

const MAX_LEN: usize = MAX_MODULUS_BITS / 8;

pub(super) fn verify<D: Digest>(
    key: &PublicKey,
    digest: &[u8],
    sig: &[u8],
) -> Result<(), InvalidSignature> {
    let k = key.modulus_len();
    let mut em = [0u8; MAX_LEN];
    let em = &mut em[..k];
    key.recover(sig, em)?;
    let mut want = [0u8; MAX_LEN];
    encode::<D>(digest, &mut want[..k]);
    if *em == want[..k] {
        Ok(())
    } else {
        Err(InvalidSignature)
    }
}

/// EMSA-PKCS1-v1_5 (RFC 8017 §9.2) into all of `out`:
/// `0x00 0x01 PS 0x00 || DigestInfo header || digest`, `PS` all `0xff`.
/// The smallest modulus, 128 bytes, leaves at least the 8 bytes of `PS`
/// the RFC requires after the longest `T` (83 bytes, SHA-512).
pub(super) fn encode<D: Digest>(digest: &[u8], out: &mut [u8]) {
    let (head, hash) = out.split_at_mut(out.len() - digest.len());
    hash.copy_from_slice(digest);
    let (head, t) = head.split_at_mut(head.len() - header_len::<D>());
    digest_info_header::<D>(t);
    let (ps, sep) = head.split_at_mut(head.len() - 1);
    sep[0] = 0x00;
    ps[0] = 0x00;
    ps[1] = 0x01;
    ps[2..].fill(0xff);
}

pub(super) const fn header_len<D: Digest>() -> usize {
    D::OID.len() + 10
}

/// The DER `DigestInfo` (RFC 8017 §9.2) up to the hash value, into all of
/// `out`: `SEQUENCE { SEQUENCE { OID, NULL }, OCTET STRING }`, the hash
/// value being the octet string's contents. Every length is below 128, so
/// each takes the one-byte short form.
pub(super) fn digest_info_header<D: Digest>(out: &mut [u8]) {
    let oid = D::OID;
    let h = D::OUTPUT_LEN;
    let (outer, rest) = out.split_at_mut(6);
    outer.copy_from_slice(&[
        0x30,
        (oid.len() + h + 8) as u8,
        0x30,
        (oid.len() + 4) as u8,
        0x06,
        oid.len() as u8,
    ]);
    let (id, tail) = rest.split_at_mut(oid.len());
    id.copy_from_slice(oid);
    tail.copy_from_slice(&[0x05, 0x00, 0x04, h as u8]);
}
