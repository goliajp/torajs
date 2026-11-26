//! The connection after its handshake, against a peer that derives the
//! same secrets: application data, `KeyUpdate`, closure and the refusals
//! of each.

extern crate std;

use std::vec::Vec;

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::sha2::Sha256;
use torajs_x509::{Cert, ServerName, UnixTime};

use super::state::{CCS_RECORD, Ccs, Link, State, Traffic};
use super::{Connection, KeyUpdateRequest};
use crate::alert::AlertDescription;
use crate::client::ServerCertVerifier;
use crate::conn::{Protect, Protection, RecvBuf, SendBuf};
use crate::error::Error;
use crate::key_schedule::{ApplicationTrafficSecret, EarlySecret, MasterSecret, Suite};
use crate::record::{ContentType, MIN_BUFFER_LEN, RecordCipher};

struct AcceptAll;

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

const SUITE: Suite<Sha256> = Suite::AES_128_GCM_SHA256;
const CPU: CpuFeatures = CpuFeatures::portable();

fn secrets() -> (
    ApplicationTrafficSecret<Sha256>,
    ApplicationTrafficSecret<Sha256>,
) {
    let master = master();
    let client = master.client_application_traffic_secret(&[1; 32]);
    let server = master.server_application_traffic_secret(&[2; 32]);
    (client, server)
}

fn master() -> MasterSecret<Sha256> {
    EarlySecret::<Sha256>::new()
        .into_handshake_secret(&[7; 32])
        .into_master_secret()
}

fn cipher(secret: &ApplicationTrafficSecret<Sha256>) -> RecordCipher {
    secret.traffic_key(SUITE).record_cipher(CPU)
}

/// The server's side: what it seals and opens, and its secrets for the
/// next generations.
struct Peer {
    tx: RecordCipher,
    rx: RecordCipher,
    client: ApplicationTrafficSecret<Sha256>,
    server: ApplicationTrafficSecret<Sha256>,
}

impl Peer {
    fn new() -> Self {
        let (client, server) = secrets();
        Peer {
            tx: cipher(&server),
            rx: cipher(&client),
            client,
            server,
        }
    }

    fn seal(&mut self, content_type: ContentType, content: &[u8]) -> Vec<u8> {
        let mut buf = std::vec![0u8; content.len() + 64];
        buf[5..5 + content.len()].copy_from_slice(content);
        let len = self
            .tx
            .seal(content_type, &mut buf, content.len(), 0)
            .unwrap();
        buf.truncate(len);
        buf
    }

    /// Opens every record of `bytes`.
    fn open_all(&mut self, bytes: &[u8]) -> Vec<(ContentType, Vec<u8>)> {
        let mut out = Vec::new();
        let mut rest = bytes.to_vec();
        while !rest.is_empty() {
            let len = 5 + usize::from(u16::from_be_bytes([rest[3], rest[4]]));
            let mut record: Vec<u8> = rest.drain(..len).collect();
            let opened = self.rx.open(&mut record).unwrap();
            out.push((opened.content_type(), record[opened.range()].to_vec()));
        }
        out
    }

    fn next_rx(&mut self) {
        let (client, _) = secrets();
        self.client = core::mem::replace(&mut self.client, client).next();
        self.rx = cipher(&self.client);
    }

    fn next_tx(&mut self) {
        let (_, server) = secrets();
        self.server = core::mem::replace(&mut self.server, server).next();
        self.tx = cipher(&self.server);
    }
}

type Conn<'b> = Connection<'static, 'b, AcceptAll>;

fn connected<'b>(recv: &'b mut [u8], send: &'b mut [u8]) -> Conn<'b> {
    let (client, server) = secrets();
    let mut link = Link::new(SendBuf::new(send), CPU, false);
    link.rx = Some(Protection::Tls13(cipher(&server)));
    link.tx = Some(Protection::Tls13(cipher(&client)));
    link.suite = Some(SUITE.cipher_suite());
    Connection {
        recv: RecvBuf::new(recv),
        state: State::Traffic256(Traffic {
            suite: SUITE,
            client,
            server,
            exporter: master().exporter_master_secret(&[3; 32]),
        }),
        link,
    }
}

fn buffers() -> (Vec<u8>, Vec<u8>) {
    (std::vec![0; MIN_BUFFER_LEN], std::vec![0; MIN_BUFFER_LEN])
}

fn feed(c: &mut Conn<'_>, bytes: &[u8]) -> Result<(), Error> {
    c.recv_buf()[..bytes.len()].copy_from_slice(bytes);
    c.recv_ack(bytes.len())
}

fn drain(c: &mut Conn<'_>) -> Vec<u8> {
    let out = c.send_buf().to_vec();
    c.send_ack(out.len()).unwrap();
    out
}

fn write(c: &mut Conn<'_>, data: &[u8]) {
    c.write_plain().unwrap()[..data.len()].copy_from_slice(data);
    c.encrypt_in_place(data.len()).unwrap();
}

fn read_all(c: &mut Conn<'_>) -> Vec<u8> {
    let data = c.read_plain().to_vec();
    c.read_ack(data.len()).unwrap();
    data
}

const APP: ContentType = ContentType::ApplicationData;
const HS: ContentType = ContentType::Handshake;

#[test]
fn application_data_goes_both_ways_without_padding() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    write(&mut c, b"ping");
    let out = drain(&mut c);
    // type 23 outside, five bytes of inner plaintext, a 16-byte tag
    assert_eq!(out[..5], [23, 3, 3, 0, 21]);
    assert_eq!(peer.open_all(&out), [(APP, b"ping".to_vec())]);

    // two records in one read; an empty one is skipped
    let mut bytes = peer.seal(APP, b"po");
    bytes.extend(peer.seal(APP, b""));
    bytes.extend(peer.seal(APP, b"ng"));
    feed(&mut c, &bytes).unwrap();
    assert_eq!(read_all(&mut c), b"po");
    assert_eq!(read_all(&mut c), b"ng");
    assert!(c.read_plain().is_empty());
}

#[test]
fn records_respect_the_servers_size_limit() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    assert_eq!(c.write_plain().unwrap().len(), 1 << 14);
    c.link.max_content = 63;
    assert_eq!(c.write_plain().unwrap().len(), 63);
    assert_eq!(c.encrypt_in_place(64), Err(Error::InvalidCall));
    // a refused call changes nothing, and recv_buf leaves the send buffer
    // alone: the offer stands until it is used
    assert_eq!(c.read_ack(1), Err(Error::InvalidCall));
    let _ = c.recv_buf();
    c.encrypt_in_place(63).unwrap();
    assert_eq!(c.encrypt_in_place(1), Err(Error::InvalidCall));
    // a call that may write into the send buffer withdraws it
    let _ = c.write_plain().unwrap();
    c.read_ack(0).unwrap();
    assert_eq!(c.encrypt_in_place(1), Err(Error::InvalidCall));
}

#[test]
fn a_full_send_buffer_offers_no_room() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    write(&mut c, &[0xaa; 1 << 14]);
    // what is left is less than a record's overhead plus a byte
    let left = MIN_BUFFER_LEN - (5 + (1 << 14) + 17);
    assert_eq!(c.write_plain().unwrap().len(), left - 22);
    c.send_ack(100).unwrap();
    assert_eq!(c.write_plain().unwrap().len(), left - 22 + 100);
    assert_eq!(c.send_ack(MIN_BUFFER_LEN), Err(Error::InvalidCall));
}

#[test]
fn close_notify_ends_the_writing_side_and_the_servers_ends_reading() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    c.close().unwrap();
    c.close().unwrap();
    assert!(c.is_closing());
    assert_eq!(
        peer.open_all(&drain(&mut c)),
        [(ContentType::Alert, std::vec![1, 0])]
    );
    assert_eq!(c.write_plain().err(), Some(Error::InvalidCall));
    assert_eq!(
        c.key_update(KeyUpdateRequest::NotRequested),
        Err(Error::InvalidCall)
    );
    // the client still reads; a KeyUpdate it is asked for goes unanswered
    feed(&mut c, &peer.seal(HS, &[24, 0, 0, 1, 1])).unwrap();
    peer.next_tx();
    assert!(c.send_buf().is_empty());
    let mut bytes = peer.seal(APP, b"last");
    bytes.extend(peer.seal(ContentType::Alert, &[1, 0]));
    bytes.extend(b"\x17\x03\x03\x00\x01garbage after the close");
    feed(&mut c, &bytes).unwrap();
    assert!(!c.peer_closed());
    assert_eq!(read_all(&mut c), b"last");
    assert!(c.peer_closed());
    assert!(c.recv_buf().is_empty());
    assert_eq!(c.recv_ack(1), Err(Error::InvalidCall));
    assert_eq!(c.error(), None);
}

/// Feeds `bytes` and checks that the connection fails with `error` and,
/// when the error has one, sends its alert under the client's key.
#[track_caller]
fn fails(bytes: &[u8], error: Error) {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    assert_eq!(feed(&mut c, bytes), Err(error));
    assert_eq!(c.error(), Some(error));
    let sent = peer.open_all(&drain(&mut c));
    match error.alert() {
        Some(alert) => assert_eq!(sent, [(ContentType::Alert, std::vec![2, u8::from(alert)])]),
        None => assert!(sent.is_empty()),
    }
    assert_eq!(c.recv_ack(0), Err(error));
    assert_eq!(c.write_plain().err(), Some(error));
    assert!(c.recv_buf().is_empty());
    // with or without an alert, no key is left
    assert!(c.link.tx.is_none() && c.link.rx.is_none());
}

#[test]
fn a_failure_without_an_alert_drops_the_write_key_at_once() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    c.link.rx.as_mut().unwrap().set_sequence_number(u64::MAX);
    let record = peer.seal(APP, b"x");
    assert_eq!(feed(&mut c, &record), Err(Error::SequenceExhausted));
    assert!(c.send_buf().is_empty());
    assert!(c.link.tx.is_none() && c.link.rx.is_none());
    // send_ack still works, with nothing to send
    c.send_ack(0).unwrap();
    assert_eq!(
        c.key_update(KeyUpdateRequest::NotRequested),
        Err(Error::SequenceExhausted)
    );
}

#[test]
fn a_protected_alert_follows_a_change_cipher_spec_still_due() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    c.link.ccs = Ccs::Due;
    c.fail(Error::DecodeError);
    let out = drain(&mut c);
    assert_eq!(out[..CCS_RECORD.len()], CCS_RECORD);
    assert_eq!(
        peer.open_all(&out[CCS_RECORD.len()..]),
        [(ContentType::Alert, std::vec![2, 50])]
    );
    assert_eq!(c.link.ccs, Ccs::Done);
}

#[test]
fn an_unprotected_alert_goes_without_a_change_cipher_spec() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    c.link.ccs = Ccs::Due;
    c.link.tx = None;
    c.fail(Error::DecodeError);
    assert_eq!(drain(&mut c), [21, 3, 3, 0, 2, 2, 50]);
}

#[test]
fn messages_after_the_handshake_are_checked() {
    let mut peer = Peer::new();
    // CertificateRequest without post_handshake_auth (§4.6.2)
    let request = [13, 0, 0, 11, 0, 0, 8, 0, 13, 0, 4, 0, 2, 4, 3];
    fails(&peer.seal(HS, &request), Error::UnexpectedMessage);
    // a KeyUpdate must end its record (§5.1)
    let mut peer = Peer::new();
    let joined = [24, 0, 0, 1, 0, 24, 0, 0, 1, 0];
    fails(&peer.seal(HS, &joined), Error::UnexpectedMessage);
    let mut peer = Peer::new();
    fails(&peer.seal(HS, &[24, 0, 0, 1, 2]), Error::IllegalParameter);
    // a NewSessionTicket with an empty ticket
    let mut peer = Peer::new();
    let ticket = [4, 0, 0, 15, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    fails(&peer.seal(HS, &ticket), Error::DecodeError);
}

#[test]
fn a_message_longer_than_its_type_allows_is_refused_before_the_rest() {
    // a KeyUpdate of two bytes, and a NewSessionTicket one byte past
    // 131 337, every vector at its ceiling, each with its header only
    let mut peer = Peer::new();
    fails(&peer.seal(HS, &[24, 0, 0, 2]), Error::DecodeError);
    let mut peer = Peer::new();
    fails(
        &peer.seal(HS, &[4, 0x02, 0x01, 0x0a, 0]),
        Error::DecodeError,
    );
    // at the ceiling the rest is waited for, by a receive buffer that
    // holds it with the record that brings its last part
    let (mut r, mut s) = buffers();
    r.resize(4 + 0x02_0109 + 22, 0);
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    feed(&mut c, &peer.seal(HS, &[4, 0x02, 0x01, 0x09, 0])).unwrap();
    assert_eq!(c.error(), None);
    assert!(drain(&mut c).is_empty());
}

#[test]
fn records_out_of_place_are_refused() {
    // application data between the parts of a handshake message
    let mut peer = Peer::new();
    let mut bytes = peer.seal(HS, &[4, 0, 0, 30, 0]);
    bytes.extend(peer.seal(APP, b"x"));
    fails(&bytes, Error::UnexpectedMessage);
    // a change_cipher_spec after the server's Finished (§5)
    fails(&[20, 3, 3, 0, 1, 1], Error::UnexpectedContentType);
    // an unprotected handshake record
    fails(&[22, 3, 3, 0, 4, 24, 0, 0, 0], Error::UnexpectedContentType);
    // a record that does not authenticate
    let mut peer = Peer::new();
    let mut record = peer.seal(APP, b"x");
    record[7] ^= 1;
    fails(&record, Error::BadRecordMac);
    // a header announcing more than a protected record may hold
    fails(&[23, 3, 3, 0x41, 0x01], Error::RecordOverflow);
}

#[test]
fn alerts_from_the_server_end_the_connection_without_an_answer() {
    let mut peer = Peer::new();
    fails(
        &peer.seal(ContentType::Alert, &[2, 40]),
        Error::PeerAlert(AlertDescription::HandshakeFailure),
    );
    // a warning level does not make an error alert harmless (§6)
    let mut peer = Peer::new();
    let error = Error::PeerAlert(AlertDescription::from(200));
    fails(&peer.seal(ContentType::Alert, &[1, 200]), error);
    let mut peer = Peer::new();
    fails(
        &peer.seal(ContentType::Alert, &[1, 0, 0]),
        Error::DecodeError,
    );

    // user_canceled is followed by close_notify (§6.1)
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    let mut bytes = peer.seal(ContentType::Alert, &[1, 90]);
    bytes.extend(peer.seal(ContentType::Alert, &[1, 0]));
    feed(&mut c, &bytes).unwrap();
    assert!(c.peer_closed());
}

#[test]
fn a_message_may_span_records_and_waits_for_unread_data() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    let ticket = [4, 0, 0, 14, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0x7e, 0, 0];
    let mut bytes = peer.seal(APP, b"first");
    bytes.extend(peer.seal(HS, &ticket[..6]));
    bytes.extend(peer.seal(HS, &ticket[6..]));
    bytes.extend(peer.seal(HS, &[24, 0, 0, 1, 0]));
    // the records after the data wait for it to be read, a byte at a time
    for b in &bytes {
        feed(&mut c, &[*b]).unwrap();
    }
    assert_eq!(c.read_plain(), b"first");
    c.read_ack(2).unwrap();
    assert_eq!(c.read_plain(), b"rst");
    assert_eq!(c.read_ack(4), Err(Error::InvalidCall));
    c.read_ack(3).unwrap();
    // the ticket was dropped and the KeyUpdate taken
    peer.next_tx();
    feed(&mut c, &peer.seal(APP, b"z")).unwrap();
    assert_eq!(read_all(&mut c), b"z");
}

#[test]
fn a_failed_connection_keeps_its_error() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    c.state = State::Failed(Error::BadFinished);
    assert_eq!(c.close(), Err(Error::BadFinished));
    let debug = std::format!("{c:?}");
    assert!(debug.contains("Failed"), "{debug}");
}

mod key_update;
mod partial;
#[cfg(feature = "tls12")]
mod tls12;
