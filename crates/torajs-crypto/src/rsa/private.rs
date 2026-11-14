//! The RSA private key in Chinese-remainder form: decoding and the
//! consistency checks. The signature primitive is in `rsasp1`.
#![forbid(unsafe_code)]

use core::fmt;

use super::{InvalidPublicKey, PublicKey};
use crate::bn::nat::{Modulus, Nat};

mod rsasp1;

/// The bytes are not an accepted RSA private key: the modulus and exponent
/// are not an accepted [`PublicKey`], a prime is even or one, `p q != n`,
/// a CRT exponent is not below its prime, `qInv` is not below `p` or
/// `qInv q mod p != 1`, or a trial signature does not verify under the
/// public key (wrong `dP` or `dQ`).
///
/// ```
/// use torajs_crypto::rsa::{InvalidPrivateKey, PrivateKey};
///
/// // 15 = 3 * 5 is far below the smallest accepted modulus
/// let key = PrivateKey::new(&[15], &[3], &[5], &[3], &[1], &[1], &[2]);
/// assert!(matches!(key, Err(InvalidPrivateKey)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InvalidPrivateKey;

impl fmt::Display for InvalidPrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid RSA private key")
    }
}

impl core::error::Error for InvalidPrivateKey {}

impl From<InvalidPublicKey> for InvalidPrivateKey {
    fn from(_: InvalidPublicKey) -> Self {
        InvalidPrivateKey
    }
}

/// An RSA private key in the Chinese-remainder form of RFC 8017 §3.2:
/// the public key `(n, e)`, the primes `p` and `q`, the CRT exponents `dP`
/// and `dQ` and the coefficient `qInv`. Wiped on drop; a clone holds its
/// own copy, wiped when that copy drops. About 6 KiB.
///
/// # Stack use
///
/// All the arithmetic runs on the stack. With a 4096-bit key, measured
/// in a release build on aarch64 Linux, signing peaks at about 15 KiB of
/// stack and [`new`](Self::new) followed by a signature at about 27 KiB
/// (the key itself included); other targets and debug builds differ.
/// Without a guard page below the stack, as on many `no_std` targets, an
/// overflow overwrites whatever memory lies below it without any error,
/// so leave the signing thread a clear margin above these figures.
///
/// Signing takes the key and an [`EntropySource`](crate::rand::EntropySource)
/// for the salt and the blinding:
///
/// ```
/// use torajs_crypto::rand::{EntropyError, EntropySource};
/// use torajs_crypto::rsa::PrivateKey;
/// use torajs_crypto::sha2::{Sha256, sha256};
///
/// # struct Os;
/// # impl EntropySource for Os {
/// #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
/// #         for (i, b) in buf.iter_mut().enumerate() {
/// #             *b = (i as u8).wrapping_mul(151).wrapping_add(7);
/// #         }
/// #         Ok(())
/// #     }
/// # }
/// # fn main() -> Result<(), Box<dyn core::error::Error>> {
/// # fn unhex(s: &str) -> Result<Vec<u8>, core::num::ParseIntError> {
/// #     let s: String = s.split_whitespace().collect();
/// #     (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16)).collect()
/// # }
/// # let n = unhex(
/// #     "a248800be5e45f9015db2fec34bcaeb8989d6ed3484a0a55a7f8de451e506e5e
/// #      b3bbf2db0a9d96188b2aa6cae34c17f52804419240dbf8129aa1cfcce2832336
/// #      b1b7ef82281058e5fbae30aa99143408a27e95dd2be57ce22004774cb3071fc9
/// #      632f6e991be21ead4bcd95143d0d8e939c00b1659a48ad8a87a0d433641b8015",
/// # )?;
/// # let p = unhex(
/// #     "d3e16442fb25d3935a913d4597679f76e07a7fdfa61089109e69e5c99a277560
/// #      cb66bf035413a4ac27888fadc1ad325e583d0c79c41fba75537b54030c5127e7",
/// # )?;
/// # let q = unhex(
/// #     "c41340b5064bf1efb99ba8857ff8d555f616deb748efdf0aa39996b179893943
/// #      1bafa8867450340cc6260a81558330259a19faf0784ecaeb03dd27119dd528a3",
/// # )?;
/// # let dp = unhex(
/// #     "5d5a423d8cc026cf16a94550c31ba1d3d3a5c56f7990718383f86e88fbc584de
/// #      e7df562b9640ad5e3870dfb513cf4690f0d9bd046d57f964362af162026c4363",
/// # )?;
/// # let dq = unhex(
/// #     "5ead213887d2d1febc33e23a9c216df9b4fb340d726588e05d40c357ece48ac6
/// #      d1ae8f04655378de962b36355f321a647db57fcaef7cb454a8a7f7be74e4c15b",
/// # )?;
/// # let qinv = unhex(
/// #     "9f8911aa0b46ca518960ac4c90c2b8f4e21ebb19d372aa140c99bb9eee6ed4b2
/// #      fff19699c922064fef2e19d17b8df841b5650eb91d18ef463ab2c5c7cb8e0b70",
/// # )?;
/// # let mut rng = Os; // the operating system's random source
/// // the fields of an RSAPrivateKey (RFC 8017 A.1.2), big-endian
/// let key = PrivateKey::new(&n, &[0x01, 0x00, 0x01], &p, &q, &dp, &dq, &qinv)?;
///
/// // RSASSA-PSS with a hash-length salt, as TLS 1.3 signs a CertificateVerify
/// let digest = sha256(b"abc");
/// let mut sig = [0u8; 512];
/// let len = key.sign_pss::<Sha256>(&digest, 32, &mut rng, &mut sig)?;
/// assert_eq!(len, key.modulus_len());
/// key.public_key().verify_pss::<Sha256>(&digest, 32, &sig[..len])?;
///
/// // RSASSA-PKCS1-v1_5 is deterministic; the source only blinds the key
/// let len = key.sign_pkcs1v15::<Sha256>(&digest, &mut rng, &mut sig)?;
/// key.public_key().verify_pkcs1v15::<Sha256>(&digest, &sig[..len])?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct PrivateKey {
    public: PublicKey,
    p: Modulus,
    q: Modulus,
    // each padded to the limb count of its prime
    dp: Nat,
    dq: Nat,
    qinv: Nat,
}

impl fmt::Debug for PrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrivateKey")
            .field("public", &self.public)
            .finish_non_exhaustive()
    }
}

impl Drop for PrivateKey {
    fn drop(&mut self) {
        self.p.wipe();
        self.q.wipe();
        self.dp.wipe();
        self.dq.wipe();
        self.qinv.wipe();
    }
}

impl PrivateKey {
    /// Builds a key from its big-endian components, as an `RSAPrivateKey`
    /// (RFC 8017 Appendix A.1.2, the contents of a PKCS #8 key) carries
    /// them: modulus `n`, public exponent `e`, primes `p` and `q`, CRT
    /// exponents `dP` and `dQ`, and `qInv = q^-1 mod p`. Leading zero bytes
    /// are ignored. The private exponent `d` is not needed: signing uses
    /// the CRT components only. Multi-prime keys are not supported.
    ///
    /// The key is checked for consistency, not for the primality of `p`
    /// and `q`: see [`InvalidPrivateKey`]. The bit lengths of `p` and `q`
    /// are treated as public, like that of `n`; the values of the secret
    /// components take part only in constant-time code, and only the
    /// verdict leaves it.
    ///
    /// # Errors
    ///
    /// [`InvalidPrivateKey`] when a check fails.
    pub fn new(
        n: &[u8],
        e: &[u8],
        p: &[u8],
        q: &[u8],
        dp: &[u8],
        dq: &[u8],
        qinv: &[u8],
    ) -> Result<Self, InvalidPrivateKey> {
        let public = PublicKey::new(n, e)?;
        let mut p = prime(p)?;
        let q = match prime(q) {
            Ok(q) => q,
            Err(err) => {
                p.wipe();
                return Err(err);
            }
        };
        // from here on an early return drops the key, which wipes it
        let mut key = PrivateKey {
            public,
            p,
            q,
            dp: Nat::ZERO,
            dq: Nat::ZERO,
            qinv: Nat::ZERO,
        };
        let (p, q) = (&key.p, &key.q);
        key.dp = below(dp, p)?;
        key.dq = below(dq, q)?;
        key.qinv = below(qinv, p)?;
        let n = key.public.modulus.modulus();
        let mut product =
            Nat::mul_add(p.modulus(), q.modulus(), &Nat::ZERO, n.len()).ok_or(InvalidPrivateKey)?;
        let pq_ok = product.ct_eq(n);
        let mut q_mod_p = p.reduce(q.modulus());
        let mut check = p.mul_mod(&key.qinv, &q_mod_p);
        let inv_ok = check.ct_eq(&Nat::one(p.len()));
        for v in [&mut product, &mut q_mod_p, &mut check] {
            v.wipe();
        }
        if !(pq_ok & inv_ok).reveal() {
            return Err(InvalidPrivateKey);
        }
        // a wrong dP or dQ passes every check above; one unblinded trial
        // signature of the public value 2 catches it
        let n_len = key.public.modulus.len();
        let two = Nat::from_be_bytes_padded(&[2], n_len).expect("one byte fits");
        let mut s = key.crt(&two);
        let ok = key.public.modulus.pow_pub(&s, key.public.e).ct_eq(&two);
        s.wipe();
        if ok.reveal() {
            Ok(key)
        } else {
            Err(InvalidPrivateKey)
        }
    }

    /// The public key `(n, e)`.
    #[must_use]
    pub fn public_key(&self) -> &PublicKey {
        &self.public
    }

    /// The modulus length `k` in bytes, the length of every signature.
    #[must_use]
    pub fn modulus_len(&self) -> usize {
        self.public.modulus_len()
    }
}

/// Decodes a prime candidate: odd and above one.
fn prime(bytes: &[u8]) -> Result<Modulus, InvalidPrivateKey> {
    let mut x = Nat::from_be_bytes(bytes).ok_or(InvalidPrivateKey)?;
    let result = if x.is_odd() && x.bits() >= 2 {
        Ok(Modulus::new(&x))
    } else {
        Err(InvalidPrivateKey)
    };
    x.wipe();
    result
}

/// Decodes a value of the limb count of `m` that must be below `m`.
fn below(bytes: &[u8], m: &Modulus) -> Result<Nat, InvalidPrivateKey> {
    let mut x = Nat::from_be_bytes_padded(bytes, m.len()).ok_or(InvalidPrivateKey)?;
    if x.ct_lt(m.modulus()).reveal() {
        Ok(x)
    } else {
        x.wipe();
        Err(InvalidPrivateKey)
    }
}
