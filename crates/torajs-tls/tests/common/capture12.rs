// the captured TLS 1.2 handshakes and how a client replays them; a test
// crate takes it with `#[path = "common/capture12.rs"] mod capture12;`
// after `mod common;` and `#[path = "common/conn.rs"] mod conn;`
#![allow(dead_code)]

use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::client::{
    ClientConfig, ClientHello, Connection, DnsName, RECOMMENDED_BUFFER_LEN, ServerCheck,
};
use torajs_tls::torajs_x509::{TrustAnchor, UnixTime, Verifier};
use torajs_tls::{Credential, MIN_BUFFER_LEN, ProtocolVersion};

use super::common::hex;

macro_rules! captures {
    ($($name:ident),*) => {
        $(mod $name {
            include!(concat!("../data/capture_tls12_", stringify!($name), ".rs"));
            pub const CAPTURE: super::Capture = super::Capture {
                name: stringify!($name),
                client_handshake: CLIENT_HANDSHAKE,
                server_handshake: SERVER_HANDSHAKE,
                request: REQUEST,
                client_rest: CLIENT_REST,
                server_rest: SERVER_REST,
                response: RESPONSE,
                suite: SUITE,
                group: GROUP,
                scheme: SCHEME,
            };
        })*
        pub const CAPTURES: &[Capture] = &[$($name::CAPTURE),*];
    };
}

/// One recorded connection, as hex.
pub struct Capture {
    pub name: &'static str,
    pub client_handshake: &'static str,
    pub server_handshake: &'static str,
    pub request: &'static str,
    pub client_rest: &'static str,
    pub server_rest: &'static str,
    pub response: &'static str,
    pub suite: &'static str,
    pub group: &'static str,
    pub scheme: &'static str,
}

captures!(
    openssl_ecdsa_aes128,
    openssl_rsa_chacha20,
    openssl_rsa_aes256,
    go_ecdsa_aes256,
    go_rsa_aes128,
    go_ecdsa_chacha20
);

/// The entropy the recorder gave the client.
pub struct Fixed(u8);

impl EntropySource for Fixed {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        for b in buf {
            self.0 = self.0.wrapping_mul(97).wrapping_add(13);
            *b = self.0;
        }
        Ok(())
    }
}

pub const CA: &[u8] = include_bytes!("../data/server/ca.crt.der");
pub const NOW: u64 = 1_800_000_000;

pub struct Buffers {
    pub recv: Vec<u8>,
    pub send: Vec<u8>,
}

impl Buffers {
    pub fn new() -> Self {
        Buffers {
            recv: vec![0; RECOMMENDED_BUFFER_LEN],
            send: vec![0; MIN_BUFFER_LEN],
        }
    }
}

pub fn anchors() -> [TrustAnchor<'static>; 1] {
    [TrustAnchor::from_root_cert_der(CA, UnixTime::from_secs(NOW)).unwrap()]
}

/// A client as the recorder made it; its `ClientHello` waits in
/// `send_buf`.
pub fn client<'a, 'b>(
    anchors: &'a [TrustAnchor<'a>],
    buffers: &'b mut Buffers,
) -> Connection<'a, 'b, Verifier<'a>> {
    client_with(None, anchors, buffers)
}

/// [`client`] with a credential, which TLS 1.2 leaves unused.
pub fn client_with<'a, 'b>(
    credential: Option<Credential<'a>>,
    anchors: &'a [TrustAnchor<'a>],
    buffers: &'b mut Buffers,
) -> Connection<'a, 'b, Verifier<'a>> {
    let config = ClientConfig::new()
        .with_server_name(DnsName::new("example.com").unwrap())
        .with_min_version(ProtocolVersion::Tls12);
    let hello = match credential {
        Some(c) => ClientHello::with_credential(config, c, &mut Fixed(1)).unwrap(),
        None => ClientHello::new(config, &mut Fixed(1)).unwrap(),
    };
    let now = UnixTime::from_secs(NOW);
    let check = ServerCheck::new(Verifier::new(anchors), now);
    let cpu = torajs_crypto::cpu::CpuFeatures::compile_time();
    Connection::new(hello, check, cpu, &mut buffers.recv, &mut buffers.send).unwrap()
}

/// Splits records into (type, content).
pub fn records(bytes: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut out = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let len = 5 + usize::from(u16::from_be_bytes([rest[3], rest[4]]));
        out.push((rest[0], rest[5..len].to_vec()));
        rest = &rest[len..];
    }
    out
}

/// The handshake messages of the server's unprotected first flight, and
/// the records from its `ChangeCipherSpec` on.
pub fn first_flight(capture: &Capture) -> (Vec<Vec<u8>>, Vec<u8>) {
    let server = hex(capture.server_handshake);
    let mut handshake = Vec::new();
    let mut rest_at = 0;
    let mut at = 0;
    for (ty, content) in records(&server) {
        let len = 5 + content.len();
        if ty == 20 {
            rest_at = at;
            break;
        }
        assert_eq!(ty, 22);
        handshake.extend_from_slice(&content);
        at += len;
    }
    let mut messages = Vec::new();
    let mut m = &handshake[..];
    while !m.is_empty() {
        let len = 4 + ((usize::from(m[1]) << 16) | (usize::from(m[2]) << 8) | usize::from(m[3]));
        messages.push(m[..len].to_vec());
        m = &m[len..];
    }
    (messages, server[rest_at..].to_vec())
}
