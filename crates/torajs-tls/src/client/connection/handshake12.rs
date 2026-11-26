//! The TLS 1.2 handshake of a [`Connection`](super::Connection): taking
//! the `ServerHello`, the server's flight and the client's answer, and
//! the server's `ChangeCipherSpec`.

use core::mem;

use torajs_crypto::cpu::CpuFeatures;

use super::state::{Ccs, Closing, Hello, Link, State};
use crate::cipher_suite::HashId;
use crate::client::ServerCertVerifier;
use crate::client::certificate::Authority;
use crate::conn::{self, Protection, message_body};
use crate::error::Error;
use crate::key_schedule::HashAlgorithm;
use crate::record::RecordHeader;
use crate::tls12::flight::{Flight12, HELLO_REQUEST, Progress12};
use crate::tls12::server_hello::{self, Offer12, ServerHello12};

/// Takes a TLS 1.2 `ServerHello` into a [`Flight12`] under the hash of
/// the suite's PRF. A dummy `change_cipher_spec` that came before it is
/// refused, since in TLS 1.2 the record means a key change, and none is
/// sent by the client either.
pub(super) fn agree<'c, V: ServerCertVerifier>(
    state: &mut State<'c, V>,
    link: &mut Link<'c, '_>,
    message: &[u8],
) -> Result<(), Error> {
    if link.ccs_received != 0 {
        return Err(Error::UnexpectedMessage);
    }
    let State::Hello(hello) = mem::replace(state, State::Failed(Error::UnexpectedMessage)) else {
        return Err(Error::UnexpectedMessage);
    };
    let config = *hello.hello.config();
    let offer = Offer12 {
        suites: config.tls12_offer().unwrap_or(&[]),
        alpn: config.alpn(),
        sent_server_name: config.server_name().is_some(),
        session_id: hello.hello.legacy_session_id(),
    };
    let server_hello = server_hello::read(message, &offer)?;
    link.ccs = Ccs::Done;
    link.suite = Some(server_hello.suite);
    link.alpn = server_hello.alpn;
    link.peer_record_size_limit = server_hello.record_size_limit;
    link.max_content = conn::max_content12(link.max_send, server_hello.record_size_limit);
    *state = flight(hello, &server_hello, message, link.cpu);
    Ok(())
}

/// The [`Flight12`] under the hash of the suite's PRF, its transcript
/// over the `ClientHello` and `message`, the `ServerHello`.
fn flight<'c, V: ServerCertVerifier>(
    hello: Hello<'c, V>,
    server_hello: &ServerHello12<'_, '_>,
    message: &[u8],
    cpu: CpuFeatures,
) -> State<'c, V> {
    let Hello {
        hello,
        mut sha256,
        mut sha384,
        verifier,
        server_name,
        now,
    } = hello;
    let authority = Authority {
        verifier,
        server_name,
        now,
    };
    match server_hello.suite.hash_id() {
        HashId::Sha256 => {
            sha256.update(message);
            State::Flight12Sha256(Flight12::new(hello, server_hello, sha256, authority, cpu))
        }
        HashId::Sha384 => {
            sha384.update(message);
            State::Flight12Sha384(Flight12::new(hello, server_hello, sha384, authority, cpu))
        }
    }
}

/// Reads a message of the server's TLS 1.2 flight. After the
/// `ServerHelloDone` it writes the client's flight and installs the
/// client's record protection; `true` once the server's `Finished`
/// checked out.
pub(super) fn read<H: HashAlgorithm, V: ServerCertVerifier>(
    flight: &mut Flight12<'_, H, V>,
    link: &mut Link<'_, '_>,
    message: &[u8],
) -> Result<bool, Error> {
    match flight.read(message)? {
        Progress12::More => Ok(false),
        Progress12::Answer => {
            let (len, tx) = flight.answer(link.send.room())?;
            link.send.commit(len);
            link.tx = Some(Protection::Tls12(tx));
            link.group = flight.group();
            link.peer_signature_scheme = flight.scheme();
            Ok(false)
        }
        Progress12::Complete => Ok(true),
    }
}

/// A `HelloRequest` after the handshake: its body must be empty, and the
/// client answers with a warning `no_renegotiation` and goes on (RFC 5246
/// §7.2.2, §7.4.1.1). Requests that come while an answer waits for room
/// share it; after the client's `close_notify` none is sent.
pub(super) fn hello_request(link: &mut Link<'_, '_>, message: &[u8]) -> Result<(), Error> {
    if !message_body(message, HELLO_REQUEST)?.is_empty() {
        return Err(Error::DecodeError);
    }
    link.tls12
        .set_no_renegotiation_due(link.closing == Closing::Open);
    Ok(())
}

/// The server's `ChangeCipherSpec` in a TLS 1.2 handshake: unprotected,
/// the single byte 1, and only once the client's `Finished` is out; it
/// installs the server's record protection.
pub(super) fn change_cipher_spec<H: HashAlgorithm, V: ServerCertVerifier>(
    flight: &mut Flight12<'_, H, V>,
    link: &mut Link<'_, '_>,
    header: &RecordHeader,
    byte: u8,
) -> Result<(), Error> {
    header.check_plaintext()?;
    if byte != 1 {
        return Err(Error::BadChangeCipherSpec);
    }
    link.rx = Some(Protection::Tls12(flight.change_cipher_spec()?));
    Ok(())
}
