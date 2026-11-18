//! The server `Connection` at each point of the handshake, against a
//! handshake message whose header has come and whose body has not: a
//! type the handshake does not take there is refused at once, as it is
//! once whole; a message no receive buffer division lets in is refused
//! at its header; the rest waits.

#[path = "common/client_auth.rs"]
mod client_auth;
mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;
#[path = "common/stepped.rs"]
mod stepped;

use client_auth::Counting;
use client_auth::{
    Hand256, P256_CERT, authed, chain, client_hello, drain, feed, message, optional,
};
use conn::{plain_record, seal};
use server::{CPU, Counter, Kind, client_config, server_config};
use stepped::HS;
use torajs_tls::record::ContentType;
use torajs_tls::server::{ClientAuth, Connection, RECOMMENDED_BUFFER_LEN};
use torajs_tls::{Error, MIN_BUFFER_LEN, NamedGroup};

/// The points of the handshake where the server reads a client's
/// handshake message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The first `ClientHello`.
    Hello,
    /// The second `ClientHello`, after a `HelloRetryRequest`.
    Retried,
    /// The client's `Certificate`, asked for.
    AwaitCert,
    /// The client's `CertificateVerify`, after its `Certificate`.
    AwaitVerify,
    /// The client's `Finished`, after an empty `Certificate`.
    AuthFinished,
    /// The client's `Finished`, no certificate asked for.
    Finished,
    /// After the handshake.
    Traffic,
}

const STAGES: [Stage; 7] = [
    Stage::Hello,
    Stage::Retried,
    Stage::AwaitCert,
    Stage::AwaitVerify,
    Stage::AuthFinished,
    Stage::Finished,
    Stage::Traffic,
];

impl Stage {
    /// The one message type the server takes at this point.
    fn takes(self) -> u8 {
        match self {
            Stage::Hello | Stage::Retried => 1,
            Stage::AwaitCert => 11,
            Stage::AwaitVerify => 15,
            Stage::AuthFinished | Stage::Finished => 20,
            Stage::Traffic => 24,
        }
    }

    fn protected(self) -> bool {
        !matches!(self, Stage::Hello | Stage::Retried)
    }
}

/// Every type RFC 8446 §4 lists, `compressed_certificate` (RFC 8879),
/// which this crate does not negotiate, `message_hash`, and types no
/// RFC defines.
const TYPES: [u8; 27] = [
    0, 1, 2, 3, 4, 5, 6, 8, 11, 12, 13, 14, 15, 16, 17, 20, 21, 22, 23, 24, 25, 42, 66, 128, 200,
    254, 255,
];

/// What the client sends at a stage.
enum Part {
    /// Handshake bytes, as one record under the key of the stage.
    Hs(Vec<u8>),
    /// A record as given.
    Raw(Vec<u8>),
}

/// The result of handing `parts` to a server with a receive buffer of
/// `recv_len` bytes at `stage`, and the alert it sent, if any.
fn at(stage: Stage, recv_len: usize, parts: &[Part]) -> (Result<(), Error>, Option<u8>) {
    let v = Counting::new();
    let (mut r, mut s) = (vec![0; recv_len], vec![0; RECOMMENDED_BUFFER_LEN]);
    match stage {
        Stage::AwaitCert | Stage::AwaitVerify | Stage::AuthFinished => {
            let srv = authed(server_config(Kind::P256), optional(&v), &mut r, &mut s);
            drive(srv, stage, parts)
        }
        _ => {
            let config = match stage {
                Stage::Retried => server_config(Kind::P256)
                    .with_groups(&[NamedGroup::X25519])
                    .unwrap(),
                _ => server_config(Kind::P256),
            };
            let srv = Connection::new(config, &mut Counter(2), CPU, &mut r, &mut s).unwrap();
            drive(srv, stage, parts)
        }
    }
}

fn drive<A: ClientAuth>(
    mut srv: Connection<'_, '_, A>,
    stage: Stage,
    parts: &[Part],
) -> (Result<(), Error>, Option<u8>) {
    let config = match stage {
        // a key share in P-256 only, for a server that takes X25519 only
        Stage::Retried => client_config()
            .with_groups(&[NamedGroup::Secp256r1, NamedGroup::X25519])
            .unwrap(),
        _ => client_config(),
    };
    let (hello, sent) = client_hello(config);
    let mut hand = None;
    match stage {
        Stage::Hello => {}
        Stage::Retried => {
            feed(&mut srv, &plain_record(HS, &sent)).unwrap();
            let out = drain(&mut srv);
            // a HelloRetryRequest is a ServerHello
            assert_eq!(out[5], 2);
        }
        _ => {
            let mut h = Hand256::start(&mut srv, hello, &sent);
            let before = match stage {
                Stage::AwaitVerify => Some(chain(&[P256_CERT])),
                Stage::AuthFinished => Some(chain(&[])),
                Stage::Traffic => Some(h.finished()),
                _ => None,
            };
            if let Some(content) = before {
                feed(&mut srv, &h.record(&content)).unwrap();
            }
            if stage == Stage::Traffic {
                assert!(!srv.is_handshaking());
            }
            hand = Some(h);
        }
    }
    let mut result = Ok(());
    for part in parts {
        let record = match (part, &mut hand) {
            (Part::Raw(bytes), _) => bytes.clone(),
            (Part::Hs(content), None) => plain_record(HS, content),
            (Part::Hs(content), Some(h)) if stage == Stage::Traffic => {
                seal(&mut h.app_tx, ContentType::Handshake, content)
            }
            (Part::Hs(content), Some(h)) => h.record(content),
        };
        result = feed(&mut srv, &record);
        if result.is_err() {
            break;
        }
    }
    let out = drain(&mut srv);
    let alert = match &mut hand {
        _ if out.is_empty() => None,
        None => {
            assert_eq!(out[..6], [21, 3, 3, 0, 2, 2], "{out:?}");
            assert_eq!(out.len(), 7);
            Some(out[6])
        }
        Some(h) => match &h.open(&out)[..] {
            [(ContentType::Alert, a)] if a.len() == 2 && a[0] == 2 => Some(a[1]),
            other => panic!("{other:?}"),
        },
    };
    assert_eq!(stage.protected(), hand.is_some());
    (result, alert)
}

#[test]
fn a_whole_message_of_a_type_not_taken_is_unexpected() {
    for stage in STAGES {
        for t in TYPES {
            if t == stage.takes() {
                continue;
            }
            for body in [&[][..], &[0; 40][..]] {
                let fed = at(stage, RECOMMENDED_BUFFER_LEN, &[Part::Hs(message(t, body))]);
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
            if t == stage.takes() {
                // the rest is waited for
                let fed = at(stage, RECOMMENDED_BUFFER_LEN, &[Part::Hs(head(t, 1, 0))]);
                assert_eq!(fed, (Ok(()), None), "{stage:?} type {t}");
                continue;
            }
            // a length that fits, and the longest the header can say
            for (len, body) in [(1, 0), ((1 << 24) - 1, 12)] {
                let fed = at(
                    stage,
                    RECOMMENDED_BUFFER_LEN,
                    &[Part::Hs(head(t, len, body))],
                );
                assert_eq!(
                    fed,
                    (Err(Error::UnexpectedMessage), Some(10)),
                    "{stage:?} type {t} length {len}"
                );
            }
        }
    }
}

/// The longest message a receive buffer of `MIN_BUFFER_LEN` takes at
/// `stage`: the buffer less the header of the record that brings the
/// last part, and, under a key, its content type and tag.
fn room(stage: Stage) -> usize {
    MIN_BUFFER_LEN - 5 - if stage.protected() { 17 } else { 0 }
}

#[test]
fn a_message_past_the_receive_buffer_is_refused_at_its_header() {
    for stage in STAGES {
        let t = stage.takes();
        // Finished and KeyUpdate are refused by their length first
        if matches!(t, 20 | 24) {
            continue;
        }
        let len = room(stage) - 4;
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
        for len in [len + 1, 20_000, (1 << 24) - 1] {
            // past the 131 396 bytes of a ClientHello or the 65 539 of a
            // CertificateVerify, a decode_error
            if (t == 1 && len > 131_396) || (t == 15 && len > 65_539) {
                continue;
            }
            let fed = at(stage, MIN_BUFFER_LEN, &[Part::Hs(head(t, len, 300))]);
            assert_eq!(
                fed,
                (Err(Error::HandshakeMessageTooLarge), Some(47)),
                "{stage:?} length {len}"
            );
        }
    }
}

#[test]
fn a_record_past_the_buffer_after_part_of_a_message() {
    // a record header announcing the longest protected record
    let record = vec![23, 3, 3, 0x41, 0x00];
    // after two bytes of a header the length is not known: the
    // caller's buffer leaves no room for a record after three bytes
    let fed = at(
        Stage::AwaitCert,
        MIN_BUFFER_LEN,
        &[Part::Hs(vec![11, 0]), Part::Raw(record.clone())],
    );
    assert_eq!(fed, (Err(Error::BufferTooSmall), Some(80)));
    let fed = at(
        Stage::AwaitCert,
        MIN_BUFFER_LEN,
        &[Part::Hs(head(11, 32, 0)), Part::Raw(record)],
    );
    assert_eq!(fed, (Err(Error::HandshakeMessageTooLarge), Some(47)));
}
