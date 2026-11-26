extern crate std;

use std::vec;
use std::vec::Vec;

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_crypto::sha2::{Sha256, sha256};
use torajs_crypto::{p256, x25519};
use torajs_x509::{Cert, ServerName, UnixTime};

use super::{Flight12, Progress12};
use crate::cipher_suite::CipherSuite;
use crate::client::certificate::Authority;
use crate::client::{ClientConfig, ClientHello, ServerCertVerifier};
use crate::conn::Protect;
use crate::error::Error;
use crate::key_schedule::Transcript;
use crate::record::ContentType;
use crate::record::tls12::Tls12Cipher;
use crate::rejection::Rejection;
use crate::tls12::secrets::MasterSecret;
use crate::tls12::server_hello::ServerHello12;

const CPU: CpuFeatures = CpuFeatures::compile_time();
const CERT: &[u8] = include_bytes!("../../../tests/data/server/p256.crt.der");
const KEY: &[u8] = include_bytes!("../../../tests/data/server/p256.key.der");
const SUITE: CipherSuite = CipherSuite::EcdheEcdsaAes128GcmSha256;
const SERVER_RANDOM: [u8; 32] = [0x5a; 32];

struct Counter(u8);

impl EntropySource for Counter {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        for b in buf {
            self.0 = self.0.wrapping_add(1);
            *b = self.0;
        }
        Ok(())
    }
}

struct AcceptAll;

impl ServerCertVerifier for AcceptAll {
    fn verify_server_cert<'a>(
        &self,
        _: &Cert<'a>,
        _: &[&'a [u8]],
        _: &ServerName<'_>,
        _: UnixTime,
    ) -> Result<(), Rejection> {
        Ok(())
    }
}

fn message(msg_type: u8, body: &[u8]) -> Vec<u8> {
    let mut m = vec![msg_type];
    m.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    m.extend_from_slice(body);
    m
}

/// The server's side, written over the crate's TLS 1.2 secrets, which
/// their own known answers check.
struct Server {
    transcript: Transcript<Sha256>,
    x25519: x25519::SecretKey,
}

impl Server {
    fn certificate() -> Vec<u8> {
        let mut entry = (CERT.len() as u32).to_be_bytes()[1..].to_vec();
        entry.extend_from_slice(CERT);
        let mut body = (entry.len() as u32).to_be_bytes()[1..].to_vec();
        body.extend_from_slice(&entry);
        message(11, &body)
    }

    fn key_exchange(&self, client_random: &[u8; 32]) -> Vec<u8> {
        let mut params = vec![3, 0, 0x1d, 32];
        params.extend_from_slice(self.x25519.public_key().as_bytes());
        let mut signed = client_random.to_vec();
        signed.extend_from_slice(&SERVER_RANDOM);
        signed.extend_from_slice(&params);
        let at = KEY.windows(5).position(|w| w == [2, 1, 1, 4, 32]).unwrap() + 5;
        let key = p256::SecretKey::from_bytes(KEY[at..at + 32].try_into().unwrap()).unwrap();
        let sig = key.sign(&sha256(&signed), &mut Counter(9)).unwrap();
        let mut der = [0u8; p256::MAX_DER_LEN];
        let der = sig.to_der(&mut der);
        let mut body = params;
        body.extend_from_slice(&[4, 3]);
        body.extend_from_slice(&(der.len() as u16).to_be_bytes());
        body.extend_from_slice(der);
        message(12, &body)
    }
}

struct Run {
    flight: Flight12<'static, Sha256, AcceptAll>,
    server: Server,
    client_random: [u8; 32],
}

fn start() -> Run {
    let hello = ClientHello::new(ClientConfig::new(), &mut Counter(0)).unwrap();
    let client_random = *hello.random();
    let mut transcript = Transcript::<Sha256>::new();
    transcript.update(b"client hello and server hello");
    let server = Server {
        transcript: transcript.clone(),
        x25519: x25519::SecretKey::from_bytes([0x77; 32]),
    };
    let sh = ServerHello12 {
        random: &SERVER_RANDOM,
        suite: SUITE,
        alpn: None,
        record_size_limit: None,
    };
    let authority = Authority {
        verifier: AcceptAll,
        server_name: ServerName::try_from("example.com").unwrap(),
        now: UnixTime::from_secs(1_800_000_000),
    };
    let flight = Flight12::new(hello, &sh, transcript, authority, CPU);
    Run {
        flight,
        server,
        client_random,
    }
}

impl Run {
    fn feed(&mut self, m: &[u8]) -> Result<Progress12, Error> {
        let progress = self.flight.read(m)?;
        if m[0] != 0 {
            self.server.transcript.update(m);
        }
        Ok(progress)
    }

    fn up_to_done(&mut self, request: bool) -> Progress12 {
        self.feed(&Server::certificate()).unwrap();
        let ske = self.server.key_exchange(&self.client_random);
        self.feed(&ske).unwrap();
        if request {
            self.feed(&message(13, &[1, 64, 0, 2, 4, 3, 0, 0])).unwrap();
        }
        self.feed(&message(14, &[])).unwrap()
    }

    /// Checks the client's flight as the server does; returns the
    /// server's Finished record and the server's own protection.
    fn answer(&mut self, request: bool) -> (Vec<u8>, Vec<u8>) {
        let mut out = [0u8; 512];
        let (len, mut tx) = self.flight.answer(&mut out).unwrap();
        let flight = &out[..len];
        let hs_len = usize::from(u16::from_be_bytes([flight[3], flight[4]]));
        let messages = &flight[5..5 + hs_len];
        let (certificate, cke) = messages.split_at(if request { 7 } else { 0 });
        if request {
            assert_eq!(certificate, [11, 0, 0, 3, 0, 0, 0]);
            self.server.transcript.update(certificate);
        }
        assert_eq!(cke[..5], [16, 0, 0, 33, 32]);
        self.server.transcript.update(cke);
        let public = x25519::PublicKey::from_bytes(cke[5..].try_into().unwrap());
        let shared = self.server.x25519.agree(&public).unwrap();
        let master = MasterSecret::extended::<Sha256>(
            shared.as_bytes(),
            self.server.transcript.hash().as_ref(),
        );
        let block = master.key_block::<Sha256>(SUITE.aead(), &SERVER_RANDOM, &self.client_random);
        let mut client =
            Tls12Cipher::new(SUITE.aead(), block.client_key(), block.client_iv(), CPU).unwrap();
        let mut server =
            Tls12Cipher::new(SUITE.aead(), block.server_key(), block.server_iv(), CPU).unwrap();
        let rest = &flight[5 + hs_len..];
        assert_eq!(rest[..6], [20, 3, 3, 0, 1, 1]);
        let mut record = rest[6..].to_vec();
        let opened = client.open(&mut record).unwrap();
        let finished = record[opened.range].to_vec();
        let want = master.verify_data::<Sha256>(true, self.server.transcript.hash().as_ref());
        assert_eq!(finished[..4], [20, 0, 0, 12]);
        assert_eq!(finished[4..], want);
        self.server.transcript.update(&finished);
        // the client's next record is sealed under the same key
        let mut probe = [0u8; 64];
        let at = tx.content_offset();
        probe[at] = 1;
        let n = tx
            .seal(ContentType::ApplicationData, &mut probe, 1)
            .unwrap();
        assert!(client.open(&mut probe[..n]).is_ok());

        let verify = master.verify_data::<Sha256>(false, self.server.transcript.hash().as_ref());
        let fin = message(20, &verify);
        let mut buf = vec![0u8; 64];
        buf[13..13 + 16].copy_from_slice(&fin);
        let n = server.seal(ContentType::Handshake, &mut buf, 16).unwrap();
        buf.truncate(n);
        (buf, fin)
    }

    fn finish(&mut self, mut record: Vec<u8>) -> Result<Progress12, Error> {
        let mut rx = self.flight.change_cipher_spec()?;
        let opened = rx.open(&mut record)?;
        let fin = record[opened.range].to_vec();
        self.flight.read(&fin)
    }
}

#[test]
fn a_handshake_runs_to_the_server_finished() {
    for request in [false, true] {
        let mut run = start();
        assert_eq!(run.up_to_done(request), Progress12::Answer);
        let (record, _) = run.answer(request);
        assert_eq!(run.finish(record), Ok(Progress12::Complete));
        assert_eq!(
            run.flight.group(),
            Some(crate::registry::NamedGroup::X25519)
        );
    }
}

#[test]
fn a_wrong_server_finished_is_a_decrypt_error() {
    let mut run = start();
    run.up_to_done(false);
    let (_, mut fin) = run.answer(false);
    fin[15] ^= 1;
    run.flight.change_cipher_spec().unwrap();
    assert_eq!(run.flight.read(&fin), Err(Error::BadFinished));
}

#[test]
fn hello_requests_are_ignored_and_left_out_of_the_transcript() {
    let mut run = start();
    for _ in 0..32 {
        assert_eq!(run.feed(&[0, 0, 0, 0]), Ok(Progress12::More));
    }
    run.up_to_done(false);
    let (record, _) = run.answer(false);
    assert_eq!(run.finish(record), Ok(Progress12::Complete));

    let mut run = start();
    for _ in 0..32 {
        run.feed(&[0, 0, 0, 0]).unwrap();
    }
    assert_eq!(run.feed(&[0, 0, 0, 0]), Err(Error::UnexpectedMessage));
    assert_eq!(start().feed(&[0, 0, 0, 1, 0]), Err(Error::DecodeError));
}

#[test]
fn messages_out_of_order_and_an_early_change_cipher_spec_are_refused() {
    let mut run = start();
    assert_eq!(
        run.flight.change_cipher_spec().err(),
        Some(Error::UnexpectedMessage)
    );
    assert_eq!(run.feed(&message(14, &[])), Err(Error::UnexpectedMessage));
    run.feed(&Server::certificate()).unwrap();
    assert_eq!(run.feed(&message(14, &[])), Err(Error::UnexpectedMessage));
    assert_eq!(
        run.flight.change_cipher_spec().err(),
        Some(Error::UnexpectedMessage)
    );
    let ske = run.server.key_exchange(&run.client_random);
    run.feed(&ske).unwrap();
    assert_eq!(run.feed(&message(14, &[0])), Err(Error::DecodeError));
    run.feed(&message(13, &[1, 64, 0, 2, 4, 3, 0, 0])).unwrap();
    assert_eq!(
        run.feed(&message(13, &[1, 64, 0, 2, 4, 3, 0, 0])),
        Err(Error::UnexpectedMessage)
    );
    assert_eq!(
        run.flight.change_cipher_spec().err(),
        Some(Error::UnexpectedMessage)
    );
    assert_eq!(run.feed(&message(14, &[])), Ok(Progress12::Answer));
    assert_eq!(
        run.feed(&message(20, &[0; 12])),
        Err(Error::UnexpectedMessage)
    );
    assert_eq!(
        run.flight.answer(&mut [0u8; 60]).err(),
        Some(Error::BufferTooSmall)
    );
    let (_, fin) = run.answer(true);
    assert_eq!(run.feed(&fin), Err(Error::UnexpectedMessage));
    run.flight.change_cipher_spec().unwrap();
    assert_eq!(
        run.flight.change_cipher_spec().err(),
        Some(Error::UnexpectedMessage)
    );
    // only the Finished may follow the server's ChangeCipherSpec
    assert_eq!(
        run.flight.read(&[0, 0, 0, 0]),
        Err(Error::UnexpectedMessage)
    );
    assert_eq!(
        run.flight.read(&message(20, &[0; 11])),
        Err(Error::DecodeError)
    );
}
