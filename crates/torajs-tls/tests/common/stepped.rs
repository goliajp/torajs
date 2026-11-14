// the server driven message by message by this crate's ClientHello and
// ServerFlight; a test crate takes it with
// `#[path = "common/stepped.rs"] mod stepped;` after `mod conn;` and
// `mod server;`
#![allow(dead_code)]

use torajs_crypto::sha2::Sha256;
use torajs_tls::client::{
    ClientConfig, ClientHello, Progress, ServerCheck, ServerFlight, ServerHelloMessage,
};
use torajs_tls::codec::split_handshake_message;
use torajs_tls::key_schedule::Transcript;
use torajs_tls::record::ContentType;
use torajs_tls::server::{Connection, ServerConfig};
use torajs_x509::Verifier;

use super::conn::open_all;
use super::server::{ANCHORS, CPU, Counter, NOW, Server};

pub const HS: u8 = 22;

/// The dummy `change_cipher_spec` record.
pub const CCS: [u8; 6] = [20, 3, 3, 0, 1, 1];

pub fn hello(config: ClientConfig<'static>) -> (ClientHello<'static>, Vec<u8>) {
    let hello = ClientHello::new(config, &mut Counter(1)).unwrap();
    let mut out = vec![0; 2048];
    let len = hello.encode(&mut out).unwrap();
    out.truncate(len);
    (hello, out)
}

pub fn new_server<'b>(
    config: ServerConfig<'static>,
    r: &'b mut [u8],
    s: &'b mut [u8],
) -> Server<'b> {
    Connection::new(config, &mut Counter(2), CPU, r, s).unwrap()
}

/// The fatal alert record of `code`, unprotected.
pub fn alert(code: u8) -> Vec<u8> {
    vec![21, 3, 3, 0, 2, 2, code]
}

/// Splits the server's output into its first record (unprotected) and
/// the protected records after it, past any dummy `change_cipher_spec`.
pub fn split_flight(out: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let len = 5 + usize::from(u16::from_be_bytes([out[3], out[4]]));
    let mut rest = &out[len..];
    if rest.starts_with(&CCS) {
        rest = &rest[6..];
    }
    (out[5..len].to_vec(), rest.to_vec())
}

pub type Flight<'c> = ServerFlight<'c, Sha256, Verifier<'static>>;

/// Reads the server's flight with this crate's client, from a
/// `ClientHello` sent as `sent`; returns the flight, complete, and the
/// content of the server's protected records.
pub fn read_flight<'c>(
    hello: &ClientHello<'c>,
    sent: &[u8],
    out: &[u8],
) -> (Flight<'c>, Vec<(ContentType, Vec<u8>)>) {
    let (server_hello, protected) = split_flight(out);
    let ServerHelloMessage::ServerHello(sh) = ServerHelloMessage::parse(&server_hello).unwrap()
    else {
        panic!("not a ServerHello");
    };
    let mut transcript = Transcript::<Sha256>::new();
    transcript.update(sent);
    transcript.update(&server_hello);
    let check = ServerCheck::new(Verifier::new(&ANCHORS[..]), NOW);
    let mut flight = ServerFlight::new(hello, &sh, transcript, check).unwrap();
    let mut rx = flight.server_traffic_key().record_cipher(CPU);
    let records = open_all(&mut rx, &protected);
    let mut messages: Vec<u8> = Vec::new();
    for (ty, content) in &records {
        assert_eq!(*ty, ContentType::Handshake);
        messages.extend(content);
    }
    let mut rest = &messages[..];
    let mut progress = Progress::More;
    while let Some((message, after)) = split_handshake_message(rest) {
        progress = flight.read(message).unwrap();
        rest = after;
    }
    assert!(rest.is_empty());
    assert_eq!(progress, Progress::Complete);
    (flight, records)
}
