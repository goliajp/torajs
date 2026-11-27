//! [`ClientAuth`], what a `ClientHello` keeps for a client that has a
//! certificate to show: its credential and the seed its signature's
//! randomness comes from.

use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::hmac::Hmac;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_crypto::sha2::Sha256;

use crate::conn::rng::{Drbg, SEED_LEN};
use crate::server::Credential;

/// A client's credential and the seed drawn with its `ClientHello`. The
/// seed is wiped on drop and never copied: a handshake gets a generator
/// derived from it.
pub(crate) struct ClientAuth<'a> {
    credential: Credential<'a>,
    seed: [u8; SEED_LEN],
}

impl Drop for ClientAuth<'_> {
    fn drop(&mut self) {
        zeroize(&mut self.seed);
    }
}

const INFO: &[u8] = b"torajs-tls client signature";

impl<'a> ClientAuth<'a> {
    pub(crate) fn new(
        credential: Credential<'a>,
        entropy: &mut impl EntropySource,
    ) -> Result<Self, EntropyError> {
        let mut auth = ClientAuth {
            credential,
            seed: [0; SEED_LEN],
        };
        entropy.fill(&mut auth.seed)?;
        Ok(auth)
    }

    pub(crate) const fn credential(&self) -> Credential<'a> {
        self.credential
    }

    /// The generator of one handshake's signature, keyed with the seed
    /// and `hello_hash`, the transcript hash up to the `ServerHello`. The
    /// hash covers both sides' random values and, after a
    /// `HelloRetryRequest`, the second `ClientHello`, so no two
    /// handshakes draw the same bytes from one seed.
    pub(crate) fn rng(&self, hello_hash: &[u8]) -> Drbg {
        let mut key = Hmac::<Sha256>::new(&self.seed)
            .chain(INFO)
            .chain(hello_hash)
            .finish();
        let rng = Drbg::from_seed(&key);
        zeroize(&mut key);
        rng
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = include_bytes!("../../tests/data/client/p256.key.der");
    const CERT: &[u8] = include_bytes!("../../tests/data/client/p256.crt.der");

    struct Fixed(u8);

    impl EntropySource for Fixed {
        fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
            buf.fill(self.0);
            Ok(())
        }
    }

    fn draw(seed: u8, hello_hash: &[u8]) -> [u8; 80] {
        let key = crate::SigningKey::from_pkcs8_der(KEY).unwrap();
        let chain = [CERT];
        let credential = Credential::new(&chain, &key).unwrap();
        let auth = ClientAuth::new(credential, &mut Fixed(seed)).unwrap();
        let mut out = [0; 80];
        auth.rng(hello_hash).fill(&mut out).unwrap();
        out
    }

    #[test]
    fn randomness_follows_the_seed_and_the_transcript() {
        let base = draw(1, &[7; 32]);
        assert_eq!(base, draw(1, &[7; 32]));
        assert_ne!(base, draw(2, &[7; 32]));
        // a second ClientHello changes the transcript, and with it the bytes
        assert_ne!(base, draw(1, &[8; 32]));
        assert_ne!(base[..32], base[32..64]);
        // a server's generator over the same 32 bytes gives other bytes
        let mut server = [0; 80];
        Drbg::new(&mut Fixed(1)).unwrap().fill(&mut server).unwrap();
        assert_ne!(base, server);
    }
}
