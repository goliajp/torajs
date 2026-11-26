//! The pseudorandom function of TLS 1.2 (RFC 5246 §5).

use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::hmac::Hmac;

use crate::key_schedule::HashAlgorithm;

/// Fills `out` with `PRF(secret, label, seed)` over the hash `H`: the
/// output blocks of `P_hash(secret, label || seed)`, cut to the length of
/// `out` (RFC 5246 §5). `seed` is given in parts, which are concatenated.
///
/// `A(0) = label || seed`, `A(i) = HMAC(secret, A(i-1))`, and block `i`
/// is `HMAC(secret, A(i) || label || seed)`; every `A(i)` and block is
/// wiped once used.
pub(crate) fn prf<H: HashAlgorithm>(secret: &[u8], label: &[u8], seed: &[&[u8]], out: &mut [u8]) {
    let keyed = Hmac::<H>::new(secret);
    let mut a = seeded(keyed.clone(), label, seed).finish();
    for chunk in out.chunks_mut(H::OUTPUT_LEN) {
        let mut block = seeded(keyed.clone().chain(a.as_ref()), label, seed).finish();
        // chunks_mut gives at most one hash output per chunk
        for (dst, src) in chunk.iter_mut().zip(block.as_ref()) {
            *dst = *src;
        }
        zeroize(block.as_mut());
        let mut next = keyed.clone().chain(a.as_ref()).finish();
        zeroize(a.as_mut());
        a = next;
        zeroize(next.as_mut());
    }
    zeroize(a.as_mut());
}

/// `mac` after absorbing `label` and the parts of `seed`.
fn seeded<H: HashAlgorithm>(mut mac: Hmac<H>, label: &[u8], seed: &[&[u8]]) -> Hmac<H> {
    mac.update(label);
    for part in seed {
        mac.update(part);
    }
    mac
}

#[cfg(test)]
mod tests;
