use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::thread;

use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_crypto::sha2::Sha256;
use torajs_tls::key_schedule::Transcript;
use torajs_tls::record::ContentType;
use torajs_tls::server::{ServerConfig, SigningKey};
use torajs_tls::torajs_x509::Verifier;

use super::{ClientMode, connection};

#[path = "../../tests/common/conn.rs"]
mod conn;
#[path = "../../tests/common/server.rs"]
mod server;
#[path = "../../tests/common/stepped.rs"]
mod stepped;
// after conn, server and stepped, which it uses
#[path = "../../tests/common/client_auth.rs"]
mod client_auth;

use client_auth::{CLIENT_ANCHORS, ClientKey, Hand256, P256_CERT, client_hello};

const KEY: &[u8] = include_bytes!("../../tests/data/server/p256.key.der");
const CERT: &[u8] = include_bytes!("../../tests/data/server/p256.crt.der");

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

/// Sends `bytes` to one connection of the example over a socket and
/// returns what came back up to the end of the stream, with what the
/// example reports for the connection.
fn exchange(bytes: &[u8]) -> (Vec<u8>, Result<String, String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let key = SigningKey::from_pkcs8_der(KEY).unwrap();
        let chain = [CERT];
        let config = ServerConfig::new(&chain, &key).unwrap();
        let (sock, _) = listener.accept().unwrap();
        connection(config, None, &mut Counter(0), sock, false).unwrap()
    });
    let mut sock = TcpStream::connect(addr).unwrap();
    sock.write_all(bytes).unwrap();
    let mut back = Vec::new();
    sock.read_to_end(&mut back).unwrap();
    // after its alert the example reads on until the client closes
    drop(sock);
    (back, server.join().unwrap())
}

#[test]
fn a_message_header_of_a_type_not_taken_is_answered_at_once() {
    // a Certificate as long as its length field allows, where the
    // ClientHello must come: refused on its header alone, without waiting
    // for the 2^24 - 1 bytes of its body
    let (back, served) = exchange(&[22, 3, 1, 0, 4, 11, 0xff, 0xff, 0xff]);
    assert_eq!(back, [21, 3, 3, 0, 2, 2, 10]);
    assert!(served.unwrap_err().contains("UnexpectedMessage"));
}

#[test]
fn a_client_hello_longer_than_its_syntax_is_answered_at_once() {
    // one byte past the 131 396 bytes a ClientHello may hold
    let len: u32 = 131_397;
    let [_, a, b, c] = len.to_be_bytes();
    let (back, served) = exchange(&[22, 3, 1, 0, 4, 1, a, b, c]);
    assert_eq!(back, [21, 3, 3, 0, 2, 2, 50]);
    assert!(served.unwrap_err().contains("DecodeError"));
}

#[test]
fn a_client_hello_that_does_not_fit_with_its_last_record_is_illegal() {
    // the longest ClientHello, 131 396 bytes, fits in the example's
    // receive buffer of 133 160 bytes on its own; its last record also
    // brings 2 000 bytes of a next message, and does not fit. A legal
    // client never sends this shape, since a ClientHello must end its
    // record; the header check cannot refuse the longest ClientHello,
    // so only a record past its end reaches this refusal
    let len: usize = 131_396;
    let mut message = vec![1, (len >> 16) as u8, (len >> 8) as u8, len as u8];
    message.resize(4 + len, 0);
    message.extend([0; 2_000]);
    let mut bytes = Vec::new();
    for chunk in message.chunks(1 << 14) {
        bytes.extend([22, 3, 1]);
        bytes.extend((chunk.len() as u16).to_be_bytes());
        bytes.extend(chunk);
    }
    let (back, served) = exchange(&bytes);
    assert_eq!(back, [21, 3, 3, 0, 2, 2, 47]);
    assert!(served.unwrap_err().contains("HandshakeMessageTooLarge"));
}

/// Reads one whole record from `sock` onto `out`.
fn read_record(sock: &mut TcpStream, out: &mut Vec<u8>) {
    let mut header = [0u8; 5];
    sock.read_exact(&mut header).unwrap();
    let mut body = vec![0; usize::from(u16::from_be_bytes([header[3], header[4]]))];
    sock.read_exact(&mut body).unwrap();
    out.extend(header);
    out.extend(body);
}

/// Connects to the example run with `--client-auth require`, answers its
/// `CertificateRequest` with `certs` signed by `key` (an empty
/// `Certificate` for none), sends a request and closes; returns the
/// records the example sent under its application key, with what it
/// reports for the connection.
fn authenticate(
    certs: &[&[u8]],
    key: Option<&ClientKey>,
) -> (Vec<(ContentType, Vec<u8>)>, Result<String, String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let key = SigningKey::from_pkcs8_der(KEY).unwrap();
        let chain = [CERT];
        let config = ServerConfig::new(&chain, &key).unwrap();
        let verifier = Verifier::new(&CLIENT_ANCHORS[..]);
        let client = Some((&verifier, ClientMode::Require));
        let (sock, _) = listener.accept().unwrap();
        connection(config, client, &mut Counter(0), sock, false).unwrap()
    });
    let mut sock = TcpStream::connect(addr).unwrap();
    let (hello, sent) = client_hello(server::client_config());
    sock.write_all(&conn::plain_record(stepped::HS, &sent))
        .unwrap();
    let mut transcript = Transcript::<Sha256>::new();
    transcript.update(&sent);
    let mut out = Vec::new();
    let mut hand = loop {
        read_record(&mut sock, &mut out);
        if let Some(hand) = Hand256::read_flight(&hello, transcript.clone(), &out) {
            break hand;
        }
    };
    let mut flight = hand.second_flight(certs, key);
    let request = b"GET / HTTP/1.1\r\nHost: example.com\r\n\r\n";
    flight.extend(conn::seal(
        &mut hand.app_tx,
        ContentType::ApplicationData,
        request,
    ));
    sock.write_all(&flight).unwrap();
    sock.shutdown(Shutdown::Write).unwrap();
    let mut back = Vec::new();
    sock.read_to_end(&mut back).unwrap();
    (hand.open(&back), server.join().unwrap())
}

#[test]
fn require_refuses_a_client_without_a_certificate() {
    let (records, served) = authenticate(&[], None);
    assert_eq!(records, [(ContentType::Alert, vec![2, 116])]);
    assert!(served.unwrap_err().contains("CertificateRequired"));
}

#[test]
fn require_takes_a_client_with_a_certificate() {
    let (records, served) = authenticate(&[P256_CERT], Some(&ClientKey::p256()));
    assert_eq!(served.unwrap(), "GET / HTTP/1.1");
    let (ty, response) = &records[0];
    assert_eq!(*ty, ContentType::ApplicationData);
    assert!(response.starts_with(b"HTTP/1.1 200 OK\r\n"));
    assert_eq!(records.last().unwrap(), &(ContentType::Alert, vec![1, 0]));
}
