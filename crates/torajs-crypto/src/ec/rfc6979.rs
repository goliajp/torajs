//! Deterministic ECDSA nonces (RFC 6979 §3.2), with the additional data
//! `k'` of §3.6 mixed into the two key updates of steps d and f.
#![forbid(unsafe_code)]

use crate::Digest;
use crate::ct::zeroize::zeroize;
use crate::hmac::Hmac;

/// The HMAC_DRBG state `(K, V)` of RFC 6979 §3.2 for one signature.
pub(crate) struct Nonces<D: Digest> {
    k: D::Output,
    v: D::Output,
    first: bool,
}

impl<D: Digest> Drop for Nonces<D> {
    fn drop(&mut self) {
        zeroize(self.k.as_mut());
        zeroize(self.v.as_mut());
    }
}

/// The octets of an HMAC output.
fn bytes<D: Digest>(o: &D::Output) -> &[u8] {
    o.as_ref()
}

impl<D: Digest> Nonces<D> {
    /// Steps b to f: `x` is `int2octets(x)` of the private key and `h` is
    /// `bits2octets(h1)`, both `rlen / 8` bytes; `extra` is `k'`.
    pub(crate) fn new(x: &[u8], h: &[u8], extra: Option<&[u8]>) -> Self {
        let mut v = D::zero_output();
        v.as_mut().fill(1);
        let mut nonces = Nonces {
            k: D::zero_output(),
            v,
            first: true,
        };
        for sep in [0u8, 1] {
            let mut mac = Hmac::<D>::new(bytes::<D>(&nonces.k))
                .chain(bytes::<D>(&nonces.v))
                .chain(&[sep])
                .chain(x)
                .chain(h);
            if let Some(extra) = extra {
                mac.update(extra);
            }
            nonces.k = mac.finish();
            nonces.v = Hmac::<D>::mac(bytes::<D>(&nonces.k), bytes::<D>(&nonces.v));
        }
        nonces
    }

    /// Step h: fills `t` with the next candidate, the octets whose
    /// `bits2int` is `k`. Every call after the first starts with the
    /// update of step h.3, which RFC 6979 also requires when a `k` in
    /// range gives `r = 0` or `s = 0`.
    pub(crate) fn next(&mut self, t: &mut [u8]) {
        if !self.first {
            self.k = Hmac::<D>::new(bytes::<D>(&self.k))
                .chain(bytes::<D>(&self.v))
                .chain(&[0])
                .finish();
            self.v = Hmac::<D>::mac(bytes::<D>(&self.k), bytes::<D>(&self.v));
        }
        self.first = false;
        for chunk in t.chunks_mut(D::OUTPUT_LEN) {
            self.v = Hmac::<D>::mac(bytes::<D>(&self.k), bytes::<D>(&self.v));
            chunk.copy_from_slice(&bytes::<D>(&self.v)[..chunk.len()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Nonces;
    use crate::sha2::{Sha256, Sha384};
    use crate::testutil::unhex;

    // the first candidates for the A.2.5 / A.2.6 "sample" signatures are
    // already below n, so they are the k the RFC lists
    fn first<D: crate::Digest>(x: &str, h: &[u8], len: usize) -> std::vec::Vec<u8> {
        let mut t = std::vec![0u8; len];
        Nonces::<D>::new(&unhex(x), h, None).next(&mut t);
        t
    }

    #[test]
    fn p256_sample_nonce() {
        let x = "c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721";
        let h = crate::sha2::sha256(b"sample");
        assert_eq!(
            first::<Sha256>(x, &h, 32),
            unhex("a6e3c57dd01abe90086538398355dd4c3b17aa873382b0f24d6129493d8aad60")
        );
    }

    #[test]
    fn p384_sample_nonce() {
        let x = "6b9d3dad2e1b8c1c05b19875b6659f4de23c3b667bf297ba\
                 9aa47740787137d896d5724e4c70a825f872c9ea60d2edf5";
        let h = crate::sha2::sha384(b"sample");
        assert_eq!(
            first::<Sha384>(x, &h, 48),
            unhex(
                "94ed910d1a099dad3254e9242ae85abde4ba15168eaf0ca8\
                 7a555fd56d10fbca2907e3e83ba95368623b8c4686915cf9"
            )
        );
    }
}
