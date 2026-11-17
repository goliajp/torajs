//! Handshake messages, in whatever state they arrive: the client's
//! hellos, its `Certificate` and `CertificateVerify` when the server
//! asked for them, its `Finished`, and its messages after the handshake.

use core::mem;

use super::hello;
use super::state::{AwaitFinished, Link, State, Traffic};
use crate::client::flight::FINISHED;
use crate::client::post_handshake::KEY_UPDATE;
use crate::codec::Reader;
use crate::conn::{Closing, message_body};
use crate::error::Error;
use crate::key_schedule::HashAlgorithm;
use crate::server::client_auth::sealed::{Hash, Hook};

/// Whether a message of `msg_type` must end its record, which the
/// caller checks before the message takes effect: a key change follows
/// it (§5.1), or, for a `ClientHello`, the server answers it.
pub(super) const fn ends_record(state: &State, msg_type: u8) -> bool {
    match state {
        State::Hello | State::Retried256(_) | State::Retried384(_) => true,
        // no key changes after the client's Certificate or
        // CertificateVerify, so its Finished may share their record
        State::ClientAuth256(_) | State::ClientAuth384(_) => false,
        State::Finished256(_) | State::Finished384(_) => msg_type == FINISHED,
        State::Traffic256(_) | State::Traffic384(_) => msg_type == KEY_UPDATE,
        State::Failed(_) => false,
    }
}

/// Reads one handshake message (header included).
pub(super) fn read(
    state: &mut State,
    link: &mut Link<'_, '_>,
    auth: &mut dyn Hook,
    message: &[u8],
) -> Result<(), Error> {
    match state {
        State::Hello | State::Retried256(_) | State::Retried384(_) => {
            hello::client_hello(state, link, auth, message)
        }
        State::ClientAuth256(_) | State::ClientAuth384(_) => {
            let Some(hash) = auth.read(message)? else {
                return Ok(());
            };
            // the transcript client authentication keeps is under the
            // suite's hash, as the state is
            *state = match (
                mem::replace(state, State::Failed(Error::HashMismatch)),
                hash,
            ) {
                (State::ClientAuth256(mut f), Hash::Sha256(h)) => {
                    f.finished_hash = h;
                    State::Finished256(f)
                }
                (State::ClientAuth384(mut f), Hash::Sha384(h)) => {
                    f.finished_hash = h;
                    State::Finished384(f)
                }
                _ => return Err(Error::HashMismatch),
            };
            Ok(())
        }
        State::Finished256(_) | State::Finished384(_) => {
            *state = match mem::replace(state, State::Failed(Error::UnexpectedMessage)) {
                State::Finished256(f) => State::Traffic256(finished(f, link, message)?),
                State::Finished384(f) => State::Traffic384(finished(f, link, message)?),
                _ => return Err(Error::UnexpectedMessage),
            };
            auth.finished();
            Ok(())
        }
        State::Traffic256(_) | State::Traffic384(_) => after_handshake(state, link, message),
        State::Failed(error) => Err(*error),
    }
}

/// Checks the client's `Finished` (§4.4.4) and switches to its
/// application traffic key.
fn finished<H: HashAlgorithm>(
    awaited: AwaitFinished<H>,
    link: &mut Link<'_, '_>,
    message: &[u8],
) -> Result<Traffic<H>, Error> {
    let verify_data = message_body(message, FINISHED)?;
    awaited
        .finished_key
        .verify(&awaited.finished_hash, verify_data)?;
    let traffic = awaited.traffic;
    link.rx = Some(
        traffic
            .client
            .traffic_key(traffic.suite)
            .record_cipher(link.cpu),
    );
    Ok(traffic)
}

/// A message after the handshake (§4.6): only a `KeyUpdate` may come,
/// since the server does not ask for a certificate after the handshake
/// (§4.6.2). It switches
/// the client's key at once and, when asked, queues the server's own.
fn after_handshake(
    state: &mut State,
    link: &mut Link<'_, '_>,
    message: &[u8],
) -> Result<(), Error> {
    let mut r = Reader::new(message);
    let msg_type = r.read_u8()?;
    let body = r.read_u24_prefixed()?;
    r.finish()?;
    if msg_type != KEY_UPDATE {
        return Err(Error::UnexpectedMessage);
    }
    let requested = match body {
        [0] => false,
        [1] => true,
        [_] => return Err(Error::IllegalParameter),
        _ => return Err(Error::DecodeError),
    };
    link.rx = Some(
        state
            .next_key(true, link.cpu)
            .ok_or(Error::UnexpectedMessage)?,
    );
    link.rx_update_requested = false;
    // as on the client: a KeyUpdate of the server's not sent yet no
    // longer asks for another, and an answer waits for the server's next
    // application data, so that requests received meanwhile get one
    // answer (§4.6.3); after close_notify nothing more is sent
    if let Some(request) = link.key_update.as_mut() {
        *request = false;
    } else if requested && link.closing == Closing::Open {
        link.answer_due = true;
    }
    Ok(())
}

/// A `KeyUpdate` message; `request` asks the peer for one in return.
pub(super) const fn key_update_message(request: bool) -> [u8; 5] {
    [KEY_UPDATE, 0, 0, 1, request as u8]
}
