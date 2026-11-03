// protects records as the trace's server would, independently of the
// crate's record layer and key schedule; a test crate takes it with
// `#[path = "common/sealer.rs"] mod sealer;` after `mod common;`
#![allow(dead_code)]

use torajs_crypto::Aead;
use torajs_crypto::gcm::Aes128Gcm;
use torajs_crypto::hmac::Hmac;
use torajs_crypto::sha2::Sha256;

use crate::common::hex_array;

/// Protects records under one traffic key and IV, sequence numbers from
/// 0; given the traffic secret, moves on to its next generation.
pub struct Sealer {
    key: Aes128Gcm,
    iv: [u8; 12],
    seq: u64,
    secret: Option<Vec<u8>>,
}

impl Sealer {
    pub fn new(key: &str, iv: &str) -> Self {
        Sealer {
            key: Aes128Gcm::new(&hex_array(key), crate::conn::CPU),
            iv: hex_array(iv),
            seq: 0,
            secret: None,
        }
    }

    /// Under the keys of a SHA-256 traffic secret (§7.3).
    pub fn from_secret(secret: &[u8]) -> Self {
        let (key, iv) = traffic_key(secret);
        Sealer {
            key: Aes128Gcm::new(&key.try_into().unwrap(), crate::conn::CPU),
            iv: iv.try_into().unwrap(),
            seq: 0,
            secret: Some(secret.to_vec()),
        }
    }

    /// Moves to the next generation of the traffic secret, as the sender
    /// of a `KeyUpdate` does right after it (§4.6.3, §7.2).
    pub fn update(&mut self) {
        let secret = self.secret.as_ref().expect("a sealer without its secret");
        *self = Sealer::from_secret(&expand_label(secret, "traffic upd", 32));
    }

    /// One record around `inner`, a `TLSInnerPlaintext` as given.
    pub fn seal(&mut self, inner: &[u8]) -> Vec<u8> {
        let len = inner.len() + 16;
        let header = [23, 3, 3, (len >> 8) as u8, len as u8];
        let mut nonce = self.iv;
        for (n, s) in nonce[4..].iter_mut().zip(self.seq.to_be_bytes()) {
            *n ^= s;
        }
        self.seq += 1;
        let mut body = inner.to_vec();
        let tag = self.key.seal(&nonce, &header, &mut body).unwrap();
        [&header[..], &body, &tag].concat()
    }
}

/// `HKDF-Expand-Label(secret, label, "", len)` with SHA-256 (RFC 8446
/// §7.1), for outputs of at most one hash block.
pub fn expand_label(secret: &[u8], label: &str, len: usize) -> Vec<u8> {
    assert!(len <= 32);
    let label = [b"tls13 ".as_slice(), label.as_bytes()].concat();
    let mut info = (len as u16).to_be_bytes().to_vec();
    info.push(label.len() as u8);
    info.extend(label);
    // empty context, then the counter of the first block
    info.extend([0, 1]);
    Hmac::<Sha256>::mac(secret, &info)[..len].to_vec()
}

/// The key and IV of a SHA-256 traffic secret (§7.3).
pub fn traffic_key(secret: &[u8]) -> (Vec<u8>, Vec<u8>) {
    (
        expand_label(secret, "key", 16),
        expand_label(secret, "iv", 12),
    )
}
