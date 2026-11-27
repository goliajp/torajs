extern crate std;

use std::vec::Vec;

use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_crypto::sha2::Sha256;
use torajs_x509::{Cert, ServerName, UnixTime};

use super::super::certificate::read_request;
use super::{ServerFlight, Step};
use crate::client::{
    ClientConfig, ClientHello, ServerCertVerifier, ServerCheck, ServerHelloMessage,
};
use crate::error::Error;
use crate::key_schedule::Transcript;

struct Fill(u8);

pub(super) fn check<V>(
    verifier: V,
    name: ServerName<'static>,
    now: UnixTime,
) -> ServerCheck<'static, V> {
    ServerCheck::new(verifier, now).with_server_name(name)
}

impl EntropySource for Fill {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        buf.fill(self.0);
        Ok(())
    }
}

pub(super) struct AcceptAll;

impl ServerCertVerifier for AcceptAll {
    fn verify_server_cert<'a>(
        &self,
        _: &Cert<'a>,
        _: &[&'a [u8]],
        _: &ServerName<'_>,
        _: UnixTime,
    ) -> Result<(), crate::Rejection> {
        Ok(())
    }
}

/// A `ServerHello` choosing TLS_AES_128_GCM_SHA256 with the X25519 base
/// point as the server's share.
pub(super) fn server_hello() -> Vec<u8> {
    let mut m = std::vec![2, 0, 0, 0, 3, 3];
    m.extend_from_slice(&[0x5a; 32]);
    m.extend_from_slice(&[0, 0x13, 0x01, 0, 0, 46]);
    m.extend_from_slice(&[0, 0x2b, 0, 2, 3, 4, 0, 0x33, 0, 36, 0, 0x1d, 0, 32, 9]);
    m.extend_from_slice(&[0; 31]);
    m[3] = (m.len() - 4) as u8;
    m
}

/// A flight whose server messages have all checked out, after a
/// `CertificateRequest` when `requested`, and the client's answer to it.
fn answered(requested: bool) -> (ServerFlight<'static, Sha256, AcceptAll>, Vec<u8>) {
    let config = ClientConfig::new().with_middlebox_compatibility(false);
    let hello = ClientHello::new(config, &mut Fill(7)).unwrap();
    let sh_bytes = server_hello();
    let ServerHelloMessage::ServerHello(sh) = ServerHelloMessage::parse(&sh_bytes).unwrap() else {
        panic!("not a ServerHello");
    };
    let name = ServerName::try_from("example.com").unwrap();
    let now = UnixTime::from_secs(0);
    let mut flight: ServerFlight<'static, Sha256, AcceptAll> =
        ServerFlight::new(&hello, &sh, Transcript::new(), check(AcceptAll, name, now)).unwrap();
    if requested {
        flight.client_cert = super::auth::ClientCert::Empty;
    }
    flight.step = Step::Complete;

    // the client's empty Certificate, then its Finished over the
    // transcript that includes it
    let certificate: &[u8] = if requested {
        &[11, 0, 0, 4, 0, 0, 0, 0]
    } else {
        &[]
    };
    let mut transcript = flight.transcript.clone();
    transcript.update(certificate);
    let verify_data = flight
        .client_secret
        .finished_key()
        .verify_data(&transcript.hash());
    let mut expected = certificate.to_vec();
    expected.extend_from_slice(&[20, 0, 0, 32]);
    expected.extend_from_slice(&verify_data);
    (flight, expected)
}

/// A `CertificateRequest` with `context` and `signature_algorithms`
/// naming ecdsa_secp256r1_sha256.
fn request(context: &[u8]) -> Vec<u8> {
    let mut body = std::vec![context.len() as u8];
    body.extend_from_slice(context);
    body.extend_from_slice(&[0, 8, 0, 13, 0, 4, 0, 2, 4, 3]);
    let mut m = std::vec![13, 0, (body.len() >> 8) as u8, body.len() as u8];
    m.extend_from_slice(&body);
    m
}

#[test]
fn a_request_context_is_refused_during_the_handshake() {
    assert_eq!(read_request(&request(b"")), Ok(&[4, 3][..]));
    for context in [&b"\0"[..], b"ctx", &[0xab; 255]] {
        assert_eq!(read_request(&request(context)), Err(Error::DecodeError));
    }
}

#[test]
fn a_certificate_request_is_answered_with_an_empty_certificate() {
    for requested in [false, true] {
        let (mut flight, expected) = answered(requested);
        assert_eq!(flight.client_flight_len(), expected.len());
        let mut out = std::vec![0xee; expected.len() + 8];
        let done = flight.finish(&mut out).unwrap();
        assert_eq!(done.written_len(), expected.len());
        assert_eq!(out[..expected.len()], expected[..]);
        assert!(out[expected.len()..].iter().all(|&b| b == 0xee));
    }
}

#[test]
fn a_short_buffer_writes_nothing() {
    let (mut flight, expected) = answered(true);
    let mut out = std::vec![0xee; expected.len() - 1];
    assert_eq!(flight.finish(&mut out).err(), Some(Error::BufferTooSmall));
    assert!(out.iter().all(|&b| b == 0xee));
    assert!(matches!(flight.step, Step::Complete));
}
