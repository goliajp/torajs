//! A client with a credential against the server of
//! `data/handshake_p384.rs`, whose every message, secret and key comes
//! from an independent implementation: a `HelloRetryRequest`, a
//! `CertificateRequest` and a `record_size_limit` of 64. The hellos are
//! the ones of a client without a credential; the answer is the
//! client's chain, a `CertificateVerify` and its `Finished` in records
//! of 63 bytes.

// the trace data is shared with other test crates; this one uses part of it
#![allow(dead_code)]

mod common;
#[path = "common/conn.rs"]
mod conn;

use common::{Script, hex, hex_array};
use conn::{AcceptAll, CPU, drain, feed, open_all, plain_record, seal};
use torajs_tls::client::{ClientConfig, ClientHello, Connection, DnsName, ServerCheck};
use torajs_tls::record::{ContentType, RecordCipher};
use torajs_tls::{Credential, MIN_BUFFER_LEN, NamedGroup, SignatureScheme, SigningKey};
use torajs_x509::UnixTime;

include!("data/handshake_p384.rs");

const ALPN: &[&[u8]] = &[b"h2", b"http/1.1"];
const NOW: UnixTime = UnixTime::from_secs(1_800_000_000);
const CCS: [u8; 6] = [20, 3, 3, 0, 1, 1];
const HS: ContentType = ContentType::Handshake;

type Conn<'b> = Connection<'static, 'b, AcceptAll>;

fn cipher(key: &str, iv: &str) -> RecordCipher {
    RecordCipher::aes_256_gcm(&hex_array(key), &hex_array(iv), CPU)
}

/// A connection of a client with `credential` whose `ClientHello` has
/// been sent: the seed of its signature is drawn after the hello's
/// values, and the hello is the trace's.
fn start<'b>(credential: Credential<'static>, r: &'b mut [u8], s: &'b mut [u8]) -> Conn<'b> {
    let config = ClientConfig::new()
        .with_groups(&[NamedGroup::X25519, NamedGroup::Secp256r1])
        .unwrap()
        .with_server_name(DnsName::new("example.com").unwrap())
        .with_alpn(ALPN)
        .unwrap();
    let mut entropy = Script::new(&[
        &hex(CLIENT_RANDOM),
        &hex(SESSION_ID),
        &hex(X25519_PRIVATE),
        &hex(P256_SEED),
        &[0x5c; 32],
    ]);
    let hello = ClientHello::with_credential(config, credential, &mut entropy).unwrap();
    assert!(entropy.bytes.is_empty());
    let check = ServerCheck::new(AcceptAll, NOW);
    let mut c = Connection::new(hello, check, CPU, r, s).unwrap();
    let mut first = vec![0x16, 3, 1, 0, 0];
    first[3..5].copy_from_slice(&(hex(CLIENT_HELLO_1).len() as u16).to_be_bytes());
    first.extend(hex(CLIENT_HELLO_1));
    assert_eq!(drain(&mut c), first);
    c
}

/// The server's `HelloRetryRequest` and dummy `change_cipher_spec`, then
/// its `ServerHello`.
fn hello_records() -> (Vec<u8>, Vec<u8>) {
    let mut retry = plain_record(22, &hex(HELLO_RETRY_REQUEST));
    retry.extend(CCS);
    (retry, plain_record(22, &hex(SERVER_HELLO)))
}

/// The server's encrypted flight, as two records split inside the
/// `Certificate`.
fn flight_records(server_hs: &mut RecordCipher) -> Vec<u8> {
    let mut flight = hex(ENCRYPTED_EXTENSIONS);
    flight.extend(hex(CERTIFICATE_REQUEST));
    let split = flight.len() + 100;
    flight.extend(hex(CERTIFICATE));
    flight.extend(hex(CERTIFICATE_VERIFY));
    flight.extend(hex(SERVER_FINISHED));
    let mut records = seal(server_hs, HS, &flight[..split]);
    records.extend(seal(server_hs, HS, &flight[split..]));
    records
}

const CLIENT_CERT: &[u8] = include_bytes!("data/client/p256.crt.der");
const CLIENT_KEY: &[u8] = include_bytes!("data/client/p256.key.der");

/// A `Certificate` with an empty context and `cert` alone, without
/// extensions.
fn certificate_of(cert: &[u8]) -> Vec<u8> {
    let n = cert.len();
    let mut certificate = vec![11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    certificate[1..4].copy_from_slice(&((n + 9) as u32).to_be_bytes()[1..]);
    certificate[5..8].copy_from_slice(&((n + 5) as u32).to_be_bytes()[1..]);
    certificate[8..11].copy_from_slice(&(n as u32).to_be_bytes()[1..]);
    certificate.extend_from_slice(cert);
    certificate.extend_from_slice(&[0, 0]);
    certificate
}

#[test]
fn a_credential_answers_the_request_within_the_servers_record_size_limit() {
    let key: &'static SigningKey =
        Box::leak(Box::new(SigningKey::from_pkcs8_der(CLIENT_KEY).unwrap()));
    let credential = Credential::new(&[CLIENT_CERT], key).unwrap();
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
    let mut c = start(credential, &mut r, &mut s);
    let (retry, server_hello) = hello_records();
    feed(&mut c, &retry).unwrap();
    // the second ClientHello is the one of a client without a credential
    let mut second = CCS.to_vec();
    second.extend(plain_record(22, &hex(CLIENT_HELLO_2)));
    assert_eq!(drain(&mut c), second);
    feed(&mut c, &server_hello).unwrap();
    let flight = flight_records(&mut cipher(SERVER_HS_KEY, SERVER_HS_IV));
    feed(&mut c, &flight).unwrap();
    assert!(!c.is_handshaking());
    let scheme = SignatureScheme::EcdsaSecp256r1Sha256;
    assert_eq!(c.local_signature_scheme(), Some(scheme));

    // record_size_limit 64: every record but the last holds 63 bytes
    let records = open_all(&mut cipher(CLIENT_HS_KEY, CLIENT_HS_IV), &drain(&mut c));
    let (last, full) = records.split_last().unwrap();
    assert!(full.len() > 4);
    assert!(
        full.iter()
            .all(|(t, content)| *t == HS && content.len() == 63)
    );
    assert!(last.0 == HS && last.1.len() <= 63);
    let messages: Vec<u8> = records
        .into_iter()
        .flat_map(|(_, content)| content)
        .collect();

    // Certificate: an empty context, the one certificate, no extensions
    let certificate = certificate_of(CLIENT_CERT);
    let (sent, rest) = messages.split_at(certificate.len());
    assert_eq!(sent, certificate);
    // CertificateVerify with the one scheme the server lists, then the
    // Finished of SHA-384
    assert_eq!(rest[0], 15);
    assert_eq!(rest[4..6], scheme.code().to_be_bytes());
    let verify_len = 4 + usize::from(u16::from_be_bytes([rest[2], rest[3]]));
    assert_eq!(rest[verify_len..verify_len + 4], [20, 0, 0, 48]);
    assert_eq!(rest.len(), verify_len + 4 + 48);
}
