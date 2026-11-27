//! [`Drbg`], the generator a server connection draws its random values
//! from after it was made, and a client the randomness of its signature.

use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::hmac::Hmac;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_crypto::sha2::Sha256;

/// Bytes drawn from the caller's source when a connection is made.
pub(crate) const SEED_LEN: usize = 32;

/// HMAC-SHA-256 in counter mode over a key extracted from a seed, the
/// expansion of HKDF (RFC 5869 §2.3) with a 64-bit counter: block `i` is
/// `HMAC(PRK, "torajs-tls server drbg" || i)`. The connection keeps no
/// reference to the caller's source, so the server random, its key
/// share and the randomness of its signature all come from here, and so
/// does the randomness of a client's signature.
pub(crate) struct Drbg {
    prk: [u8; 32],
    counter: u64,
}

// shared by both ends; the ends differ in seed derivation
const INFO: &[u8] = b"torajs-tls server drbg";

impl Drbg {
    pub(crate) fn new(entropy: &mut impl EntropySource) -> Result<Self, EntropyError> {
        let mut seed = [0u8; SEED_LEN];
        let filled = entropy.fill(&mut seed);
        let prk = Hmac::<Sha256>::mac(&[], &seed);
        zeroize(&mut seed);
        filled.map(|()| Drbg { prk, counter: 0 })
    }

    /// A generator over a seed the caller holds, and wipes.
    pub(crate) fn from_seed(seed: &[u8; SEED_LEN]) -> Self {
        let prk = Hmac::<Sha256>::mac(&[], seed);
        Drbg { prk, counter: 0 }
    }
}

impl Drbg {
    /// Fills `buf`; the generator cannot fail.
    pub(crate) fn fill_bytes(&mut self, buf: &mut [u8]) {
        for chunk in buf.chunks_mut(32) {
            let mut block = Hmac::<Sha256>::new(&self.prk)
                .chain(INFO)
                .chain(&self.counter.to_be_bytes())
                .finish();
            self.counter += 1;
            chunk.copy_from_slice(&block[..chunk.len()]);
            zeroize(&mut block);
        }
    }
}

impl EntropySource for Drbg {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        self.fill_bytes(buf);
        Ok(())
    }
}

impl Drop for Drbg {
    fn drop(&mut self) {
        zeroize(&mut self.prk);
    }
}

#[cfg(test)]
mod tests {
    use super::Drbg;
    use torajs_crypto::rand::{EntropyError, EntropySource};

    struct Fixed(u8);

    impl EntropySource for Fixed {
        fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
            buf.fill(self.0);
            Ok(())
        }
    }

    #[test]
    fn blocks_differ_and_follow_the_seed() {
        let (mut a, mut b, mut c) = (
            Drbg::new(&mut Fixed(1)).unwrap(),
            Drbg::new(&mut Fixed(1)).unwrap(),
            Drbg::new(&mut Fixed(2)).unwrap(),
        );
        let (mut x, mut y, mut z) = ([0u8; 80], [0u8; 80], [0u8; 80]);
        a.fill(&mut x).unwrap();
        b.fill(&mut y[..40]).unwrap();
        b.fill(&mut y[40..]).unwrap();
        c.fill(&mut z).unwrap();
        // 40 bytes take two blocks, so the second call starts a fresh one
        assert_eq!(x[..40], y[..40]);
        assert_ne!(x[40..], y[40..]);
        assert_ne!(x[..32], x[32..64]);
        assert_ne!(x, z);
    }
}
