// hands a byte stream to a Connection in random pieces, with random calls
// from the application side, and checks the connection's invariants on the
// way; a test crate takes it with `#[path = "common/drive.rs"] mod drive;`
// after the `mutate` module
#![allow(dead_code)]

use torajs_tls::Error;
use torajs_tls::client::{Connection, KeyUpdateRequest, ServerCertVerifier};

use crate::mutate::{Rng, chunks};

/// How a run over one stream ended.
#[derive(Debug)]
pub struct Outcome {
    pub error: Option<Error>,
    pub handshake_done: bool,
    pub peer_closed: bool,
    /// The application data the connection handed out, in order.
    pub app_data: Vec<u8>,
    /// Calls to `recv_ack`.
    pub acks: u64,
}

pub fn drive<V: ServerCertVerifier>(
    c: &mut Connection<'_, '_, V>,
    stream: &[u8],
    rng: &mut Rng,
) -> Outcome {
    let mut out = Outcome {
        error: None,
        handshake_done: false,
        peer_closed: false,
        app_data: Vec::new(),
        acks: 0,
    };
    let mut rest = stream;
    let mut pieces = chunks(rng, stream.len()).into_iter();
    loop {
        if rng.chance(4, 5) {
            drain_send(c);
        }
        read_some(c, rng, &mut out.app_data);
        if !c.is_handshaking() && c.error().is_none() {
            out.handshake_done = true;
            app_calls(c, rng);
        }
        if let Some(error) = c.error() {
            check_failed(c, error);
            out.error = Some(error);
            break;
        }
        if rest.is_empty() {
            break;
        }
        let room = c.recv_buf().len();
        if room == 0 {
            if c.peer_closed() {
                assert_eq!(c.recv_ack(1), Err(Error::InvalidCall));
                break;
            }
            if c.read_plain().is_empty() {
                panic!("stalled: no room to receive, nothing to read, no error");
            }
            continue;
        }
        let want = pieces.next().unwrap_or(rest.len());
        let n = want.min(room).min(rest.len());
        c.recv_buf()[..n].copy_from_slice(&rest[..n]);
        rest = &rest[n..];
        out.acks += 1;
        match c.recv_ack(n) {
            Ok(()) => {}
            Err(Error::InvalidCall) => panic!("recv_ack refused {n} bytes it offered room for"),
            Err(error) => {
                check_failed(c, error);
                out.error = Some(error);
                break;
            }
        }
    }
    if out.error.is_none() {
        while !c.read_plain().is_empty() {
            let n = c.read_plain().len();
            out.app_data.extend_from_slice(c.read_plain());
            if let Err(error) = c.read_ack(n) {
                check_failed(c, error);
                out.error = Some(error);
                break;
            }
        }
    }
    out.handshake_done |= !c.is_handshaking() && c.error().is_none();
    out.peer_closed = c.peer_closed();
    out
}

fn drain_send<V: ServerCertVerifier>(c: &mut Connection<'_, '_, V>) {
    while !c.send_buf().is_empty() {
        let n = c.send_buf().len();
        // an error here ends the connection; the caller sees it in error()
        if c.send_ack(n).is_err() {
            break;
        }
    }
}

fn read_some<V: ServerCertVerifier>(
    c: &mut Connection<'_, '_, V>,
    rng: &mut Rng,
    sink: &mut Vec<u8>,
) {
    let len = c.read_plain().len();
    if len == 0 || rng.chance(1, 4) {
        return;
    }
    let n = rng.range(1, len);
    sink.extend_from_slice(&c.read_plain()[..n]);
    let before = c.error();
    match c.read_ack(n) {
        Ok(()) => {}
        Err(Error::InvalidCall) => panic!("read_ack refused {n} of {len} bytes"),
        Err(error) => {
            assert_eq!(before, None);
            assert_eq!(c.error(), Some(error));
        }
    }
}

/// Application calls after the handshake: writes, key updates, closure.
/// `InvalidCall` must leave the connection as it was; any other error
/// must be the one the connection keeps.
fn app_calls<V: ServerCertVerifier>(c: &mut Connection<'_, '_, V>, rng: &mut Rng) {
    let result = match rng.below(40) {
        0..=3 => match c.write_plain() {
            Ok(room) if !room.is_empty() => {
                let n = rng.range(0, room.len().min(300));
                room[..n].fill(0x61);
                c.encrypt_in_place(n)
            }
            Ok(_) => Ok(()),
            Err(error) => Err(error),
        },
        4 => c.key_update(if rng.chance(1, 2) {
            KeyUpdateRequest::Requested
        } else {
            KeyUpdateRequest::NotRequested
        }),
        5 => c.close(),
        _ => Ok(()),
    };
    match result {
        Ok(()) => {}
        Err(Error::InvalidCall) => assert_eq!(c.error(), None),
        Err(error) => assert_eq!(c.error(), Some(error)),
    }
}

/// Once failed, the connection holds the error, takes and hands out
/// nothing, and refuses every operation with that error.
pub fn check_failed<V: ServerCertVerifier>(c: &mut Connection<'_, '_, V>, error: Error) {
    assert_ne!(error, Error::InvalidCall);
    assert_eq!(c.error(), Some(error));
    assert!(c.recv_buf().is_empty());
    assert!(c.read_plain().is_empty());
    assert_eq!(c.recv_ack(0), Err(error));
    assert_eq!(c.recv_ack(1), Err(error));
    assert_eq!(c.read_ack(0), Err(error));
    assert_eq!(c.write_plain().err(), Some(error));
    assert_eq!(c.key_update(KeyUpdateRequest::NotRequested), Err(error));
    assert_eq!(c.export_keying_material(b"x", b"", &mut [0; 8]), Err(error));
    assert_eq!(c.close(), Err(error));
    // the alert, if any, can still go out
    while !c.send_buf().is_empty() {
        let n = c.send_buf().len();
        assert_eq!(c.send_ack(n), Ok(()));
    }
    assert_eq!(c.error(), Some(error));
}
