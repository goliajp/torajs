//! The client `Connection` at each point of the handshake before it
//! completes, against a handshake message whose header has come and
//! whose body has not: a type the handshake does not take there is
//! refused at once, as it is once whole; a message no division into
//! records lets the receive buffer hold is refused at its header; the
//! rest waits. The server's records are protected as the RFC 8448 §3
//! trace's server would.

// the trace data is shared with other test crates; this one uses part of it
#![allow(dead_code)]

mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/flight.rs"]
mod flight;
#[path = "common/sealer.rs"]
mod sealer;

use common::hex;
use conn::{CPU, drain, feed, plain_record};
use flight::{AcceptAll, NOW, message, server_messages, trace_config, trace_flight, trace_hello};
use sealer::Sealer;
use torajs_tls::client::{Connection, RECOMMENDED_BUFFER_LEN, ServerCheck};
use torajs_tls::{Error, MIN_BUFFER_LEN};
use torajs_x509::ServerName;

include!("data/rfc8448_s3_keys.rs");

const HS: u8 = 22;

/// The points of the handshake where the client reads a server's
/// handshake message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The `ServerHello`.
    Hello,
    /// The `ServerHello` after a `HelloRetryRequest`.
    Retried,
    EncryptedExtensions,
    /// A `CertificateRequest` or the `Certificate`.
    CertificateOrRequest,
    /// The `Certificate`, after a `CertificateRequest`.
    Certificate,
    CertificateVerify,
    Finished,
}

const STAGES: [Stage; 7] = [
    Stage::Hello,
    Stage::Retried,
    Stage::EncryptedExtensions,
    Stage::CertificateOrRequest,
    Stage::Certificate,
    Stage::CertificateVerify,
    Stage::Finished,
];

/// A `CertificateRequest` with an empty context and
/// `signature_algorithms` of `ecdsa_secp256r1_sha256`.
const CERTIFICATE_REQUEST: [u8; 15] = [13, 0, 0, 11, 0, 0, 8, 0, 13, 0, 4, 0, 2, 4, 3];

impl Stage {
    /// The message types the client takes at this point.
    fn takes(self) -> &'static [u8] {
        match self {
            Stage::Hello | Stage::Retried => &[2],
            Stage::EncryptedExtensions => &[8],
            Stage::CertificateOrRequest => &[11, 13],
            Stage::Certificate => &[11],
            Stage::CertificateVerify => &[15],
            Stage::Finished => &[20],
        }
    }

    /// The server's messages before this point, in one record.
    fn before(self) -> Vec<u8> {
        let [ee, cert, cv, _] = server_messages();
        match self {
            Stage::Hello | Stage::Retried | Stage::EncryptedExtensions => Vec::new(),
            Stage::CertificateOrRequest => ee,
            Stage::Certificate => [ee, CERTIFICATE_REQUEST.to_vec()].concat(),
            Stage::CertificateVerify => [ee, cert].concat(),
            Stage::Finished => [ee, cert, cv].concat(),
        }
    }
}

/// Every type RFC 8446 §4 lists, `compressed_certificate` (RFC 8879),
/// which this crate does not negotiate, `message_hash`, and types no
/// RFC defines.
const TYPES: [u8; 27] = [
    0, 1, 2, 3, 4, 5, 6, 8, 11, 12, 13, 14, 15, 16, 17, 20, 21, 22, 23, 24, 25, 42, 66, 128, 200,
    254, 255,
];

/// The trace's `HelloRetryRequest`, asking for a P-256 share.
fn hello_retry_record() -> Vec<u8> {
    let mut body = hex("0303");
    body.extend(hex(
        "cf21ad74e59a6111be1d8c021e65b891c2a211167abb8c5e079e09e2c8a8339c",
    ));
    body.extend(hex("00 1301 00 000c 002b00020304 003300020017"));
    plain_record(HS, &message(2, &body))
}

/// What the server sends at a stage.
enum Part {
    /// Handshake bytes, as one record under the key of the stage.
    Hs(Vec<u8>),
    /// A record as given.
    Raw(Vec<u8>),
}

/// The result of handing `parts` to a client with a receive buffer of
/// `recv_len` bytes at `stage`, and the alert it sent, if any.
fn at(stage: Stage, recv_len: usize, parts: &[Part]) -> (Result<(), Error>, Option<u8>) {
    let (mut r, mut s) = (vec![0; recv_len], vec![0; MIN_BUFFER_LEN]);
    let mut c = match stage {
        Stage::Hello | Stage::Retried => {
            let name = ServerName::try_from("server").unwrap();
            let check = ServerCheck::new(AcceptAll, NOW).with_server_name(name);
            let hello = trace_hello(trace_config());
            Connection::new(hello, check, CPU, &mut r, &mut s).unwrap()
        }
        _ => {
            let flight = trace_flight(trace_config(), AcceptAll, NOW);
            Connection::from_flight(flight, CPU, &mut r, &mut s).unwrap()
        }
    };
    drain(&mut c);
    let mut server = Sealer::from_secret(&hex(SERVER_HS_TRAFFIC));
    match stage {
        Stage::Hello => {}
        Stage::Retried => {
            feed(&mut c, &hello_retry_record()).unwrap();
            // the second ClientHello
            let second = drain(&mut c);
            assert_eq!((second[0], second[5]), (HS, 1));
        }
        _ => {
            let before = stage.before();
            if !before.is_empty() {
                feed(&mut c, &server.seal(&[&before[..], &[HS]].concat())).unwrap();
            }
        }
    }
    let protected = !matches!(stage, Stage::Hello | Stage::Retried);
    let mut result = Ok(());
    for part in parts {
        let record = match part {
            Part::Raw(bytes) => bytes.clone(),
            Part::Hs(content) if protected => server.seal(&[&content[..], &[HS]].concat()),
            Part::Hs(content) => plain_record(HS, content),
        };
        result = feed(&mut c, &record);
        if result.is_err() {
            break;
        }
    }
    let out = drain(&mut c);
    let alert = if out.is_empty() {
        None
    } else if protected {
        // the client's first protected record, out of the compatibility
        // mode, as the trace's client is
        let code = result.err().and_then(|e| e.alert()).map(u8::from).unwrap();
        let expected = Sealer::from_secret(&hex(CLIENT_HS_TRAFFIC)).seal(&[2, code, 21]);
        assert_eq!(out, expected, "{stage:?}");
        Some(code)
    } else {
        assert_eq!(out[..6], [21, 3, 3, 0, 2, 2], "{out:?}");
        assert_eq!(out.len(), 7);
        Some(out[6])
    };
    (result, alert)
}

#[test]
fn a_whole_message_of_a_type_not_taken_is_unexpected() {
    for stage in STAGES {
        for t in TYPES {
            if stage.takes().contains(&t) {
                continue;
            }
            for body in [&[][..], &[0; 40][..]] {
                let fed = at(stage, MIN_BUFFER_LEN, &[Part::Hs(message(t, body))]);
                assert_eq!(
                    fed,
                    (Err(Error::UnexpectedMessage), Some(10)),
                    "{stage:?} type {t} body {}",
                    body.len()
                );
            }
        }
    }
}

/// The header of a handshake message of `msg_type` and `len` bytes,
/// followed by `body` bytes of its body.
fn head(msg_type: u8, len: usize, body: usize) -> Vec<u8> {
    let mut m = vec![msg_type, (len >> 16) as u8, (len >> 8) as u8, len as u8];
    m.resize(4 + body.min(len), 0);
    m
}

#[test]
fn a_header_of_a_type_not_taken_is_unexpected_at_once() {
    for stage in STAGES {
        for t in TYPES {
            if stage.takes().contains(&t) {
                // the rest is waited for
                let fed = at(stage, MIN_BUFFER_LEN, &[Part::Hs(head(t, 1, 0))]);
                assert_eq!(fed, (Ok(()), None), "{stage:?} type {t}");
                continue;
            }
            for (len, body) in [(1, 0), ((1 << 24) - 1, 12)] {
                let fed = at(stage, MIN_BUFFER_LEN, &[Part::Hs(head(t, len, body))]);
                assert_eq!(
                    fed,
                    (Err(Error::UnexpectedMessage), Some(10)),
                    "{stage:?} type {t} length {len}"
                );
            }
        }
    }
}

#[test]
fn a_message_past_the_receive_buffer_is_refused_at_its_header() {
    // a ServerHello and a Certificate: the buffer less the header of the
    // record that brings the last part, and, under a key, its content
    // type and tag
    for (stage, t, room) in [
        (Stage::Hello, 2, MIN_BUFFER_LEN - 5),
        (Stage::Retried, 2, MIN_BUFFER_LEN - 5),
        (Stage::CertificateOrRequest, 11, MIN_BUFFER_LEN - 22),
        (Stage::Certificate, 11, MIN_BUFFER_LEN - 22),
    ] {
        let len = room - 4;
        let fed = at(stage, MIN_BUFFER_LEN, &[Part::Hs(head(t, len, 300))]);
        assert_eq!(fed, (Ok(()), None), "{stage:?}");
        // and it comes in whole: refused for what it holds, not its length
        let message = head(t, len, len);
        let (a, b) = message.split_at(304);
        let (result, _) = at(
            stage,
            MIN_BUFFER_LEN,
            &[Part::Hs(a.into()), Part::Hs(b.into())],
        );
        assert!(
            !matches!(
                result,
                Ok(()) | Err(Error::HandshakeMessageTooLarge | Error::BufferTooSmall)
            ),
            "{stage:?} {result:?}"
        );
        for len in [len + 1, 60_000] {
            let fed = at(stage, MIN_BUFFER_LEN, &[Part::Hs(head(t, len, 300))]);
            assert_eq!(
                fed,
                (Err(Error::HandshakeMessageTooLarge), Some(47)),
                "{stage:?} length {len}"
            );
        }
    }
    // a Certificate as long as its length field says
    let fed = at(
        Stage::CertificateOrRequest,
        RECOMMENDED_BUFFER_LEN,
        &[Part::Hs(head(11, (1 << 24) - 1, 300))],
    );
    assert_eq!(fed, (Err(Error::HandshakeMessageTooLarge), Some(47)));
    // EncryptedExtensions, CertificateRequest and CertificateVerify within
    // their syntax, past the recommended buffer
    for (stage, t) in [
        (Stage::EncryptedExtensions, 8),
        (Stage::CertificateOrRequest, 13),
        (Stage::CertificateVerify, 15),
    ] {
        let fed = at(
            stage,
            RECOMMENDED_BUFFER_LEN,
            &[Part::Hs(head(t, 40_000, 300))],
        );
        assert_eq!(
            fed,
            (Err(Error::HandshakeMessageTooLarge), Some(47)),
            "{stage:?}"
        );
    }
}
