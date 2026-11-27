extern crate std;

use std::vec::Vec;

use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_crypto::sha2::Sha256;
use torajs_x509::{ServerName, UnixTime};

use super::super::tests::{AcceptAll, check, server_hello};
use super::super::{Progress, ServerFlight, Step};
use crate::client::{ClientConfig, ClientHello, ServerHelloMessage};
use crate::error::Error;
use crate::key_schedule::Transcript;
use crate::registry::SignatureScheme;
use crate::server::{Credential, SigningKey};

/// A `CertificateRequest` with an empty context whose
/// `signature_algorithms` holds `schemes`, two bytes each.
fn request_listing(schemes: &[u8]) -> Vec<u8> {
    let n = schemes.len() as u8;
    let mut m = std::vec![13, 0, 0, n + 9, 0, 0, n + 6, 0, 13, 0, n + 2, 0, n];
    m.extend_from_slice(schemes);
    m
}

const RSA_CERT: &[u8] = include_bytes!("../../../../tests/data/client/rsa2048.crt.der");
const RSA_KEY: &[u8] = include_bytes!("../../../../tests/data/client/rsa2048.key.der");
const P256_CERT: &[u8] = include_bytes!("../../../../tests/data/client/p256.crt.der");
const P256_KEY: &[u8] = include_bytes!("../../../../tests/data/client/p256.key.der");
const INT: &[u8] = include_bytes!("../../../../tests/data/client/int.crt.der");

/// A long-period generator: RSA signing refuses a source whose bytes
/// repeat.
struct Xorshift(u64);

impl EntropySource for Xorshift {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        for b in buf {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            *b = (self.0 >> 24) as u8;
        }
        Ok(())
    }
}

fn credential(chain: &[&'static [u8]], key: &[u8]) -> Credential<'static> {
    let key = std::boxed::Box::leak(std::boxed::Box::new(
        SigningKey::from_pkcs8_der(key).unwrap(),
    ));
    Credential::new(std::vec::Vec::leak(chain.to_vec()), key).unwrap()
}

/// A flight that has read the server's `EncryptedExtensions`, of a
/// client with `credential`.
fn flight_of(credential: Option<Credential<'static>>) -> ServerFlight<'static, Sha256, AcceptAll> {
    let config = ClientConfig::new().with_middlebox_compatibility(false);
    let hello = match credential {
        Some(c) => ClientHello::with_credential(config, c, &mut Xorshift(7)).unwrap(),
        None => ClientHello::new(config, &mut Xorshift(7)).unwrap(),
    };
    let sh_bytes = server_hello();
    let ServerHelloMessage::ServerHello(sh) = ServerHelloMessage::parse(&sh_bytes).unwrap() else {
        panic!("not a ServerHello");
    };
    let name = ServerName::try_from("example.com").unwrap();
    let check = check(AcceptAll, name, UnixTime::from_secs(0));
    let mut flight = ServerFlight::new(&hello, &sh, Transcript::new(), check).unwrap();
    assert_eq!(flight.read(&[8, 0, 0, 2, 0, 0]), Ok(Progress::More));
    flight
}

/// A `Certificate` with an empty context and `chain`, no entry with
/// extensions.
fn certificate_of(chain: &[&[u8]]) -> Vec<u8> {
    let mut certificate = std::vec![11, 0, 0, 0, 0, 0, 0, 0];
    for cert in chain {
        certificate.extend_from_slice(&(cert.len() as u32).to_be_bytes()[1..]);
        certificate.extend_from_slice(cert);
        certificate.extend_from_slice(&[0, 0]);
    }
    let list = certificate.len() - 8;
    certificate[1..4].copy_from_slice(&((list + 4) as u32).to_be_bytes()[1..]);
    certificate[5..8].copy_from_slice(&(list as u32).to_be_bytes()[1..]);
    certificate
}

#[test]
fn a_credential_answers_a_request_with_its_chain_and_a_signature() {
    let (rsa, p256) = (&[RSA_CERT][..], &[P256_CERT, INT][..]);
    let cases = [
        (rsa, RSA_KEY, SignatureScheme::RsaPssRsaeSha256),
        (p256, P256_KEY, SignatureScheme::EcdsaSecp256r1Sha256),
    ];
    for (chain, key, scheme) in cases {
        let credential = credential(chain, key);
        let mut flight = flight_of(Some(credential));
        // rsa_pkcs1_sha256 and rsa_pss_pss_sha256 come first and are passed over
        let listed = [4, 1, 8, 9, 4, 3, 8, 4];
        assert_eq!(flight.read(&request_listing(&listed)), Ok(Progress::More));
        assert!(flight.signs());
        flight.step = Step::Complete;

        let certificate = certificate_of(credential.chain());
        let bound = flight.client_flight_len();
        let mut transcript = flight.transcript.clone();
        let mut out = std::vec![0xee; bound + 8];
        let done = flight.finish(&mut out).unwrap();
        let len = done.written_len();
        assert!(len <= bound);
        assert!(out[bound..].iter().all(|&b| b == 0xee));
        assert_eq!(done.local_signature_scheme(), Some(scheme));

        let (sent, rest) = out[..len].split_at(certificate.len());
        assert_eq!(sent, certificate);
        // CertificateVerify: the scheme, then a signature that fills the message
        assert_eq!(rest[0], 15);
        let verify_len = 4 + usize::from(u16::from_be_bytes([rest[2], rest[3]]));
        assert_eq!(rest[4..6], scheme.code().to_be_bytes());
        let signature = usize::from(u16::from_be_bytes([rest[6], rest[7]]));
        assert_eq!(verify_len, 8 + signature);
        if scheme == SignatureScheme::RsaPssRsaeSha256 {
            assert_eq!((signature, len), (256, bound));
        }
        // the Finished covers both messages
        transcript.update(&certificate);
        transcript.update(&rest[..verify_len]);
        let verify_data = flight
            .client_secret
            .finished_key()
            .verify_data(&transcript.hash());
        assert_eq!(rest[verify_len..verify_len + 4], [20, 0, 0, 32]);
        assert_eq!(rest[verify_len + 4..], verify_data.as_ref()[..]);
    }
}

#[test]
fn a_request_no_scheme_of_the_credential_fits_ends_the_handshake() {
    let rsa = || Some(credential(&[RSA_CERT], RSA_KEY));
    let p256 = || Some(credential(&[P256_CERT], P256_KEY));
    let refused = [
        // rsa_pkcs1_sha256 alone: PKCS #1 v1.5 never signs a CertificateVerify
        (rsa(), &[4, 1][..]),
        // rsa_pss_pss_sha256 is for an id-RSASSA-PSS key
        (rsa(), &[8, 9]),
        (rsa(), &[4, 3, 5, 3]),
        (p256(), &[8, 4, 5, 3]),
    ];
    for (credential, listed) in refused {
        let mut flight = flight_of(credential);
        assert_eq!(
            flight.read(&request_listing(listed)),
            Err(Error::HandshakeFailure),
            "{listed:?}"
        );
        assert!(matches!(flight.step, Step::Failed));
        assert_eq!(
            flight.finish(&mut [0; 4096]).err(),
            Some(Error::UnexpectedMessage)
        );
    }
    // without a credential the same request is answered as ever
    let mut flight = flight_of(None);
    assert_eq!(flight.read(&request_listing(&[4, 1])), Ok(Progress::More));
    assert!(!flight.signs());
    assert_eq!(flight.client_flight_len(), 8 + 36);
}

#[test]
fn a_credential_is_not_used_without_a_request() {
    let mut with = flight_of(Some(credential(&[RSA_CERT], RSA_KEY)));
    let mut without = flight_of(None);
    for flight in [&mut with, &mut without] {
        flight.step = Step::Complete;
        assert!(!flight.signs());
        assert_eq!(flight.client_flight_len(), 36);
    }
    let (mut a, mut b) = ([0u8; 36], [0u8; 36]);
    assert_eq!(with.finish(&mut a).unwrap().local_signature_scheme(), None);
    without.finish(&mut b).unwrap();
    assert_eq!(a, b);
}
