// the server's encrypted flight of RFC 8448 §3, and what the flight tests
// build it with; a test crate takes it with
// `#[path = "common/flight.rs"] mod flight;` after `mod common;`
#![allow(dead_code)]

use torajs_crypto::sha2::Sha256;
use torajs_tls::Error;
use torajs_tls::client::{
    ClientConfig, ClientHello, DnsName, ServerCertVerifier, ServerCheck, ServerFlight, ServerHello,
    ServerHelloMessage,
};
use torajs_tls::codec::split_handshake_message;
use torajs_tls::key_schedule::Transcript;
use torajs_x509::{Cert, ServerName, UnixTime};

use crate::common::{Script, hex};

include!("../data/rfc8448_s3.rs");

const CLIENT_RANDOM: &str = "cb34ecb1e78163ba1c38c6dacb196a6dffa21a8d9912ec18a2ef6283024dece7";
const CLIENT_X25519_PRIVATE: &str =
    "49af42ba7f7994852d713ef2784bcbcaa7911de26adc5642cb634540e7ea5005";

/// 2020-09-13, inside the trace certificate's validity (2016-07-30 to
/// 2026-07-30).
pub const NOW: UnixTime = UnixTime::from_secs(1_600_000_000);

/// The trace's client: server name "server", no session id.
pub fn trace_config() -> ClientConfig<'static> {
    ClientConfig::new()
        .with_server_name(DnsName::new("server").unwrap())
        .with_middlebox_compatibility(false)
}

pub fn trace_hello(config: ClientConfig<'static>) -> ClientHello<'static> {
    let mut entropy = Script::new(&[
        &hex(CLIENT_RANDOM),
        &hex(CLIENT_X25519_PRIVATE),
        &[0x5e; 32],
    ]);
    ClientHello::new(config, &mut entropy).unwrap()
}

/// The flight after the trace's `ServerHello`, over the trace's own
/// `ClientHello` (which carries offers this crate does not make).
pub fn trace_flight<V: ServerCertVerifier>(
    config: ClientConfig<'static>,
    verifier: V,
    now: UnixTime,
) -> ServerFlight<'static, Sha256, V> {
    let server_hello = hex(SERVER_HELLO_PAYLOAD);
    let ServerHelloMessage::ServerHello(sh) = ServerHelloMessage::parse(&server_hello).unwrap()
    else {
        panic!("not a ServerHello");
    };
    flight_from(&trace_hello(config), &sh, verifier, now)
}

fn flight_from<V: ServerCertVerifier>(
    hello: &ClientHello<'static>,
    sh: &ServerHello<'_>,
    verifier: V,
    now: UnixTime,
) -> ServerFlight<'static, Sha256, V> {
    let mut transcript = Transcript::new();
    transcript.update(&hex(CLIENT_HELLO_PAYLOAD));
    transcript.update(&hex(SERVER_HELLO_PAYLOAD));
    // the name sent in server_name, given again
    let name = ServerName::try_from("server").unwrap();
    let check = ServerCheck::new(verifier, now).with_server_name(name);
    ServerFlight::new(hello, sh, transcript, check).unwrap()
}

/// `EncryptedExtensions`, `Certificate`, `CertificateVerify` and
/// `Finished`, as the server's one handshake record carries them.
pub fn server_messages() -> [Vec<u8>; 4] {
    let content = hex(SERVER_HS_PAYLOAD);
    let mut rest = &content[..];
    let mut out: [Vec<u8>; 4] = Default::default();
    for slot in &mut out {
        let (message, tail) = split_handshake_message(rest).unwrap();
        *slot = message.to_vec();
        rest = tail;
    }
    assert!(rest.is_empty());
    out
}

/// The trace's server certificate, a self-signed 1024-bit RSA one.
pub fn trace_cert() -> Vec<u8> {
    let certificate = &server_messages()[1];
    // type and length, empty context, list length, entry length
    let len = usize::from(certificate[9]) << 8 | usize::from(certificate[10]);
    certificate[11..11 + len].to_vec()
}

/// A handshake message of type `msg_type` around `body`.
pub fn message(msg_type: u8, body: &[u8]) -> Vec<u8> {
    let mut m = vec![msg_type];
    m.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    m.extend_from_slice(body);
    m
}

/// An extension block with a two-byte length prefix.
pub fn extensions(exts: &[(u16, &[u8])]) -> Vec<u8> {
    let mut block = Vec::new();
    for (ty, data) in exts {
        block.extend_from_slice(&ty.to_be_bytes());
        block.extend_from_slice(&(data.len() as u16).to_be_bytes());
        block.extend_from_slice(data);
    }
    let mut out = (block.len() as u16).to_be_bytes().to_vec();
    out.extend_from_slice(&block);
    out
}

/// Accepts every chain.
pub struct AcceptAll;

impl ServerCertVerifier for AcceptAll {
    fn verify_server_cert<'a>(
        &self,
        _: &Cert<'a>,
        _: &[&'a [u8]],
        _: &ServerName<'_>,
        _: UnixTime,
    ) -> Result<(), torajs_tls::Rejection> {
        Ok(())
    }
}

/// Refuses every chain with one rejection.
pub struct Refuse(pub torajs_tls::Rejection);

impl ServerCertVerifier for Refuse {
    fn verify_server_cert<'a>(
        &self,
        _: &Cert<'a>,
        _: &[&'a [u8]],
        _: &ServerName<'_>,
        _: UnixTime,
    ) -> Result<(), torajs_tls::Rejection> {
        Err(self.0)
    }
}

/// Asserts that `message` is refused with `error` and that the flight is
/// over afterwards.
#[track_caller]
pub fn refused<V: ServerCertVerifier>(
    flight: &mut ServerFlight<'_, Sha256, V>,
    message: &[u8],
    error: Error,
) {
    assert_eq!(flight.read(message), Err(error));
    assert_eq!(flight.read(message), Err(Error::UnexpectedMessage));
}
