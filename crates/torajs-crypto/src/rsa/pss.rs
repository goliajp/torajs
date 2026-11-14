//! RSASSA-PSS verification (RFC 8017 §8.1.2) with EMSA-PSS (§9.1.2) and
//! MGF1 (§B.2.1) over the message hash.
#![forbid(unsafe_code)]

use super::{InvalidSignature, MAX_MODULUS_BITS, PublicKey};
use crate::Digest;

const MAX_LEN: usize = MAX_MODULUS_BITS / 8;

pub(super) fn verify<D: Digest>(
    key: &PublicKey,
    digest: &[u8],
    salt_len: usize,
    sig: &[u8],
) -> Result<(), InvalidSignature> {
    let k = key.modulus_len();
    let mut buf = [0u8; MAX_LEN];
    let buf = &mut buf[..k];
    key.recover(sig, buf)?;
    let em_bits = key.modulus.modulus().bits() - 1;
    // emLen is k - 1 when modBits - 1 is a multiple of 8; the integer must
    // then fit in emLen bytes (I2OSP in §8.1.2 step 2c)
    let (top, em) = buf.split_at_mut(k - em_bits.div_ceil(8));
    if top.iter().any(|&b| b != 0) {
        return Err(InvalidSignature);
    }
    decode::<D>(digest, salt_len, em, em_bits)
}

/// EMSA-PSS-VERIFY (RFC 8017 §9.1.2, steps 3 to 14) on the encoded
/// message `em` of `em_bits` bits; `em` is unmasked in place.
fn decode<D: Digest>(
    m_hash: &[u8],
    salt_len: usize,
    em: &mut [u8],
    em_bits: usize,
) -> Result<(), InvalidSignature> {
    let h_len = D::OUTPUT_LEN;
    let em_len = em.len();
    // the smallest modulus gives em_len = 128 > h_len + 2, so this does
    // not underflow
    if salt_len > em_len - h_len - 2 || em[em_len - 1] != 0xbc {
        return Err(InvalidSignature);
    }
    let (db, rest) = em.split_at_mut(em_len - h_len - 1);
    let h = &rest[..h_len];
    let top_mask = 0xff >> (8 * em_len - em_bits);
    if db[0] & !top_mask != 0 {
        return Err(InvalidSignature);
    }
    mgf1_xor::<D>(h, db);
    db[0] &= top_mask;
    // PS must be zeros and the separator 0x01; every byte is looked at
    let (ps, rest) = db.split_at(db.len() - salt_len - 1);
    let (sep, salt) = (rest[0], &rest[1..]);
    if ps.iter().fold(sep ^ 0x01, |acc, &b| acc | b) != 0 {
        return Err(InvalidSignature);
    }
    let h2 = D::new().chain(&[0; 8]).chain(m_hash).chain(salt).finish();
    if h2.as_ref() == h {
        Ok(())
    } else {
        Err(InvalidSignature)
    }
}

/// XORs MGF1(`seed`, `out.len()`) (RFC 8017 §B.2.1) into `out`.
pub(super) fn mgf1_xor<D: Digest>(seed: &[u8], out: &mut [u8]) {
    for (counter, chunk) in (0u32..).zip(out.chunks_mut(D::OUTPUT_LEN)) {
        let mask = D::new().chain(seed).chain(&counter.to_be_bytes()).finish();
        for (o, m) in chunk.iter_mut().zip(mask.as_ref()) {
            *o ^= m;
        }
    }
}
