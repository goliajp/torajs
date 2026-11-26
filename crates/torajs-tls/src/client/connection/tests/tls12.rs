//! A TLS 1.2 connection after its handshake: no renegotiation, no
//! half-closed connection, no KeyUpdate.

use super::*;
use crate::conn::Protect;
use crate::record::AeadAlgorithm;
use crate::record::tls12::Tls12Cipher;
use crate::registry::ProtocolVersion;

fn gcm(key: u8) -> Tls12Cipher {
    Tls12Cipher::new(AeadAlgorithm::Aes128Gcm, &[key; 16], &[key; 4], CPU).unwrap()
}

/// The server's side of a TLS 1.2 connection.
struct Server12 {
    tx: Tls12Cipher,
    rx: Tls12Cipher,
}

impl Server12 {
    fn seal(&mut self, content_type: ContentType, content: &[u8]) -> Vec<u8> {
        let mut buf = std::vec![0u8; content.len() + 64];
        let at = self.tx.content_offset();
        buf[at..at + content.len()].copy_from_slice(content);
        let len = self.tx.seal(content_type, &mut buf, content.len()).unwrap();
        buf.truncate(len);
        buf
    }

    fn open_all(&mut self, bytes: &[u8]) -> Vec<(ContentType, Vec<u8>)> {
        let mut out = Vec::new();
        let mut rest = bytes.to_vec();
        while !rest.is_empty() {
            let len = 5 + usize::from(u16::from_be_bytes([rest[3], rest[4]]));
            let mut record: Vec<u8> = rest.drain(..len).collect();
            let opened = self.rx.open(&mut record).unwrap();
            out.push((opened.content_type, record[opened.range].to_vec()));
        }
        out
    }
}

fn connected12<'b>(recv: &'b mut [u8], send: &'b mut [u8]) -> (Conn<'b>, Server12) {
    let mut link = Link::new(SendBuf::new(send), CPU, false);
    link.rx = Some(Protection::Tls12(gcm(2)));
    link.tx = Some(Protection::Tls12(gcm(1)));
    link.suite = Some(crate::CipherSuite::EcdheEcdsaAes128GcmSha256);
    let c = Connection {
        recv: RecvBuf::new(recv),
        state: State::Traffic12,
        link,
    };
    (
        c,
        Server12 {
            tx: gcm(2),
            rx: gcm(1),
        },
    )
}

fn drain(c: &mut Conn<'_>) -> Vec<u8> {
    let out = c.send_buf().to_vec();
    c.send_ack(out.len()).unwrap();
    out
}

#[test]
fn a_hello_request_gets_a_warning_no_renegotiation() {
    let (mut recv, mut send) = buffers();
    let (mut c, mut s) = connected12(&mut recv, &mut send);
    let two = [s.seal(ContentType::Handshake, &[0, 0, 0, 0, 0, 0, 0, 0])].concat();
    feed(&mut c, &two).unwrap();
    // two requests in one record get one answer
    assert_eq!(
        s.open_all(&drain(&mut c)),
        [(ContentType::Alert, std::vec![1, 100])]
    );
    assert_eq!(c.protocol_version(), Some(ProtocolVersion::Tls12));
    // the connection goes on
    let data = s.seal(ContentType::ApplicationData, b"more");
    feed(&mut c, &data).unwrap();
    assert_eq!(c.read_plain(), b"more");
    // a request with a body is a decode_error
    let (mut recv, mut send) = buffers();
    let (mut c, mut s) = connected12(&mut recv, &mut send);
    let bad = s.seal(ContentType::Handshake, &[0, 0, 0, 1, 0]);
    assert_eq!(feed(&mut c, &bad), Err(Error::DecodeError));
}

#[test]
fn other_handshake_messages_after_the_handshake_are_refused() {
    for message in [
        &[2u8, 0, 0, 0][..],
        &[1, 0, 0, 0],
        &[4, 0, 0, 0],
        &[24, 0, 0, 1, 0],
    ] {
        let (mut recv, mut send) = buffers();
        let (mut c, mut s) = connected12(&mut recv, &mut send);
        let record = s.seal(ContentType::Handshake, message);
        assert_eq!(
            feed(&mut c, &record),
            Err(Error::UnexpectedMessage),
            "{message:?}"
        );
    }
}

#[test]
fn close_notify_is_answered_at_once() {
    let (mut recv, mut send) = buffers();
    let (mut c, mut s) = connected12(&mut recv, &mut send);
    let close = s.seal(ContentType::Alert, &[1, 0]);
    feed(&mut c, &close).unwrap();
    assert!(c.peer_closed() && c.is_closing());
    assert_eq!(
        s.open_all(&drain(&mut c)),
        [(ContentType::Alert, std::vec![1, 0])]
    );
    assert_eq!(c.write_plain().err(), Some(Error::InvalidCall));
}

#[test]
fn tls_1_2_has_no_key_update_or_exporter() {
    let (mut recv, mut send) = buffers();
    let (mut c, _) = connected12(&mut recv, &mut send);
    assert_eq!(
        c.key_update(KeyUpdateRequest::Requested),
        Err(Error::InvalidCall)
    );
    assert_eq!(
        c.export_keying_material(b"label", b"", &mut [0; 8]),
        Err(Error::InvalidCall)
    );
    assert!(c.error().is_none());
}

#[test]
fn a_worn_aes_gcm_key_closes_the_connection_instead() {
    let (mut recv, mut send) = buffers();
    let (mut c, mut s) = connected12(&mut recv, &mut send);
    c.link
        .tx
        .as_mut()
        .unwrap()
        .set_sequence_number((1 << 24) - 1);
    s.rx.set_sequence_number((1 << 24) - 1);
    assert!(c.write_plain().unwrap().is_empty());
    assert_eq!(
        s.open_all(&drain(&mut c)),
        [(ContentType::Alert, std::vec![1, 0])]
    );
    assert_eq!(c.write_plain().err(), Some(Error::SequenceExhausted));
    // the receiving side asks for nothing either
    let (mut recv, mut send) = buffers();
    let (mut c, mut s) = connected12(&mut recv, &mut send);
    c.link
        .rx
        .as_mut()
        .unwrap()
        .set_sequence_number((1 << 24) - 1);
    s.tx.set_sequence_number((1 << 24) - 1);
    let data = s.seal(ContentType::ApplicationData, b"x");
    feed(&mut c, &data).unwrap();
    assert!(c.send_buf().is_empty());
}

#[test]
fn the_record_size_limit_bounds_tls_1_2_content_whole() {
    for (limit, want) in [
        (64u16, 64usize),
        (1 << 14, 1 << 14),
        ((1 << 14) + 1, 1 << 14),
    ] {
        let (mut recv, mut send) = (
            std::vec![0; MIN_BUFFER_LEN],
            std::vec![0; 2 * MIN_BUFFER_LEN],
        );
        let (mut c, _) = connected12(&mut recv, &mut send);
        c.link.peer_record_size_limit = Some(limit);
        c.set_max_send_fragment(1 << 14).unwrap();
        assert_eq!(c.write_plain().unwrap().len(), want, "{limit}");
    }
}
