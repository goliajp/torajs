// a client made with a credential against this crate's server that asks
// for a certificate; a test crate takes it with
// `#[path = "common/client_cred.rs"] mod client_cred;` after `mod conn;`,
// `mod server;`, `mod stepped;` and `mod client_auth;`
#![allow(dead_code)]

use std::sync::LazyLock;

use torajs_tls::client::{self, ClientConfig, ClientHello, ServerCheck};
use torajs_tls::server::{ClientAuth, RECOMMENDED_BUFFER_LEN};
use torajs_tls::{Credential, Error, SigningKey};
use torajs_x509::Verifier;

use super::client_auth::{P256_CERT, P256_KEY, RSA_CERT, RSA_KEY};
use super::server::{ANCHORS, CPU, Counter, NOW};

pub const P384_CERT: &[u8] = include_bytes!("../data/client/p384.crt.der");
pub const P384_KEY: &[u8] = include_bytes!("../data/client/p384.key.der");

pub type Client<'b> = client::Connection<'static, 'b, Verifier<'static>>;

pub static RSA: LazyLock<SigningKey> =
    LazyLock::new(|| SigningKey::from_pkcs8_der(RSA_KEY).unwrap());
pub static P256: LazyLock<SigningKey> =
    LazyLock::new(|| SigningKey::from_pkcs8_der(P256_KEY).unwrap());
pub static P384: LazyLock<SigningKey> =
    LazyLock::new(|| SigningKey::from_pkcs8_der(P384_KEY).unwrap());

pub fn rsa() -> Credential<'static> {
    Credential::new(&[RSA_CERT], &RSA).unwrap()
}

pub fn p256() -> Credential<'static> {
    Credential::new(&[P256_CERT], &P256).unwrap()
}

pub fn p384() -> Credential<'static> {
    Credential::new(&[P384_CERT], &P384).unwrap()
}

pub fn bufs() -> (Vec<u8>, Vec<u8>) {
    (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    )
}

/// A `ClientHello` for `credential`, or without one. The draws of the
/// hello are the same either way.
pub fn hello(
    config: ClientConfig<'static>,
    credential: Option<Credential<'static>>,
) -> ClientHello<'static> {
    let entropy = &mut Counter(1);
    match credential {
        Some(c) => ClientHello::with_credential(config, c, entropy).unwrap(),
        None => ClientHello::new(config, entropy).unwrap(),
    }
}

/// A client with `credential`, or without one; its `ClientHello` waits
/// in `send_buf`.
pub fn client<'b>(
    config: ClientConfig<'static>,
    credential: Option<Credential<'static>>,
    r: &'b mut [u8],
    s: &'b mut [u8],
) -> Client<'b> {
    let check = ServerCheck::new(Verifier::new(&ANCHORS[..]), NOW);
    client::Connection::new(hello(config, credential), check, CPU, r, s).unwrap()
}

/// What each side sent, and the first error of each.
#[derive(Default)]
pub struct Trace {
    pub client: Vec<Vec<u8>>,
    pub client_error: Option<Error>,
    pub server_error: Option<Error>,
}

/// Moves bytes both ways until neither side has any to send. Each entry
/// of `Trace::client` is what the client had to send at one turn.
pub fn pump<A: ClientAuth>(
    c: &mut Client<'_>,
    s: &mut torajs_tls::server::Connection<'_, '_, A>,
) -> Trace {
    let mut trace = Trace::default();
    loop {
        let mut moved = false;
        if !c.send_buf().is_empty() {
            let bytes = c.send_buf().to_vec();
            c.send_ack(bytes.len()).unwrap();
            for piece in bytes.chunks(4096) {
                if trace.server_error.is_some() {
                    break;
                }
                s.recv_buf()[..piece.len()].copy_from_slice(piece);
                trace.server_error = s.recv_ack(piece.len()).err();
            }
            trace.client.push(bytes);
            moved = true;
        }
        if !s.send_buf().is_empty() {
            let bytes = s.send_buf().to_vec();
            s.send_ack(bytes.len()).unwrap();
            for piece in bytes.chunks(4096) {
                if trace.client_error.is_some() {
                    break;
                }
                c.recv_buf()[..piece.len()].copy_from_slice(piece);
                trace.client_error = c.recv_ack(piece.len()).err();
            }
            moved = true;
        }
        if !moved {
            return trace;
        }
    }
}

/// The records in `bytes`, as (content type, length of the fragment).
pub fn records(mut bytes: &[u8]) -> Vec<(u8, usize)> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let len = usize::from(u16::from_be_bytes([bytes[3], bytes[4]]));
        out.push((bytes[0], len));
        bytes = &bytes[5 + len..];
    }
    out
}
