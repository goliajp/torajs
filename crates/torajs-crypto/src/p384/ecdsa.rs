//! ECDSA verification on P-384 (FIPS 186-5 §6.4.2) in the DER and the
//! IEEE P1363 `r || s` signature encodings.
#![forbid(unsafe_code)]

use super::params::P384;
use crate::sha2::Sha384;

crate::ec::signature::curve_signature!(P384, 6, 384, "P-384", Sha384, "SHA-384", "p384");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha2::sha384;
    use crate::testutil::unhex;

    const N: &str = "ffffffffffffffffffffffffffffffffffffffffffffffff\
                     c7634d81f4372ddf581a0db248b0a77aecec196accc52973";
    const N_MINUS_1: &str = "ffffffffffffffffffffffffffffffffffffffffffffffff\
                             c7634d81f4372ddf581a0db248b0a77aecec196accc52972";

    fn p1363(r: &str, s: &str) -> Result<Signature, InvalidSignature> {
        let bytes: [u8; 96] = unhex(&std::format!("{r}{s}")).try_into().unwrap();
        Signature::from_bytes(&bytes)
    }

    fn one() -> std::string::String {
        std::format!("{:096x}", 1)
    }

    /// A signature of SHA-384("sample"), computed with Python integers
    /// from a fixed private key and nonce.
    fn sample() -> (PublicKey, Signature) {
        let q = PublicKey::from_sec1(&unhex(
            "04ec3a4e415b4e19a4568618029f427fa5da9a8bc4ae92e02e06aae5286b300c64\
             def8f0ea9055866064a254515480bc138015d9b72d7d57244ea8ef9ac0c6218967\
             08a59367f9dfb9f54ca84b3f1c9db1288b231c3ae0d4fe7344fd2533264720",
        ))
        .unwrap();
        let sig = p1363(
            "94edbb92a5ecb8aad4736e56c691916b3f88140666ce9fa73d64c4ea95ad133c\
             81a648152e44acf96e36dd1e80fabe46",
            "99ef4aeb15f178cea1fe40db2603138f130e740a19624526203b6351d0a3a94f\
             a329c145786e679e7b82c71a38628ac8",
        )
        .unwrap();
        (q, sig)
    }

    #[test]
    fn sample_signature_verifies() {
        let (q, sig) = sample();
        assert_eq!(q.verify(&sha384(b"sample"), &sig), Ok(()));
        assert_eq!(q.verify(&sha384(b"test"), &sig), Err(InvalidSignature));
        // only the leftmost 384 bits of a longer digest count
        let mut long = [0x5au8; 64];
        long[..48].copy_from_slice(&sha384(b"sample"));
        assert_eq!(q.verify(&long, &sig), Ok(()));
        let swapped = Signature { r: sig.s, s: sig.r };
        assert_eq!(
            q.verify(&sha384(b"sample"), &swapped),
            Err(InvalidSignature)
        );
    }

    #[test]
    fn short_digest_is_taken_whole() {
        // signed over 16 zero bytes || a0..af with the same key
        let (q, _) = sample();
        let sig = p1363(
            "d8a17e55b8e2f47bc369fd9616695ce273dce4e307830a65f5a4a9aa8967c987\
             aeea7ad365677a13bfd65c3fe5a66939",
            "4edbaaa4d462b76b7bbfd8f30d53d5a10c8cb89e5bb1ac9c20871fe26bfec69f\
             3a528e8bc2b7dcf33cf8eb96fa04ca80",
        )
        .unwrap();
        let tail: [u8; 16] = core::array::from_fn(|i| 0xa0 + i as u8);
        let mut full = [0u8; 32];
        full[16..].copy_from_slice(&tail);
        assert_eq!(q.verify(&full, &sig), Ok(()));
        assert_eq!(q.verify(&tail, &sig), Ok(()));
        assert_eq!(q.verify(&tail[1..], &sig), Err(InvalidSignature));
    }

    #[test]
    fn range_of_r_and_s() {
        let (one, zero, ff) = (one(), std::format!("{:096x}", 0), "ff".repeat(48));
        let (one, zero, ff) = (one.as_str(), zero.as_str(), ff.as_str());
        assert!(p1363(one, N_MINUS_1).is_ok());
        assert!(p1363(N_MINUS_1, one).is_ok());
        for (r, s) in [(zero, one), (one, zero), (N, one), (one, N), (ff, one)] {
            assert_eq!(p1363(r, s), Err(InvalidSignature), "{r} {s}");
        }
        let der_n = unhex(&std::format!("3036023100{N}020101"));
        assert_eq!(Signature::from_der(&der_n), Err(InvalidSignature));
        let der_ok = unhex(&std::format!("3036023100{N_MINUS_1}020101"));
        assert!(Signature::from_der(&der_ok).is_ok());
    }

    #[test]
    fn encodings_round_trip() {
        let (_, sig) = sample();
        assert_eq!(Signature::from_bytes(&sig.to_bytes()), Ok(sig));
        let mut buf = [0u8; MAX_DER_LEN];
        let der = sig.to_der(&mut buf);
        // both values have their top bit set, so both take a zero byte
        assert_eq!(der.len(), MAX_DER_LEN);
        assert_eq!(&der[..5], &[0x30, 0x66, 0x02, 0x31, 0x00]);
        assert_eq!(Signature::from_der(der), Ok(sig));
        assert_eq!(
            std::format!("{InvalidSignature}"),
            "invalid P-384 signature"
        );
    }
}
