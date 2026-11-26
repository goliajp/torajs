//! Handshake messages, in whatever state they arrive: the server's
//! hello, its encrypted flight and the client's answer, and the messages
//! after the handshake.

use core::mem;

use super::handshake12;
use super::state::{Closing, Hello, Link, State, Traffic};
use crate::cipher_suite::HashId;
use crate::client::flight::FINISHED;
use crate::client::post_handshake::{self, KEY_UPDATE, NEW_SESSION_TICKET, PostHandshake};
use crate::client::server_hello::SERVER_HELLO;
use crate::client::server_hello::version::{Offered, sniff};
use crate::client::{
    HelloRetryRequest, Progress, ServerCertVerifier, ServerCheck, ServerFlight, ServerHello,
    ServerHelloMessage,
};
use crate::conn::{self, Protect, Protection};
use crate::error::Error;
use crate::key_schedule::HashAlgorithm;
use crate::record::{ContentType, HEADER_LEN, MAX_PLAINTEXT_LEN, RecordHeader};

/// Whether `message` must end its record, which the caller checks
/// before the message takes effect: a key change follows it (§5.1), or,
/// for a `HelloRetryRequest`, the server waits for the second
/// `ClientHello`. A TLS 1.2 `ServerHello` changes no key, and the server's
/// first flight may follow it in the same record (RFC 5246 §6.2.1).
pub(super) fn ends_record<V>(state: &State<'_, V>, link: &Link<'_, '_>, message: &[u8]) -> bool {
    let msg_type = message.first().copied().unwrap_or_default();
    match state {
        State::Hello(_) => !takes_tls12(state, link, message),
        State::Flight256(_) | State::Flight384(_) => msg_type == FINISHED,
        State::Traffic256(_) | State::Traffic384(_) => msg_type == KEY_UPDATE,
        #[cfg(feature = "tls12")]
        State::Flight12Sha256(_) | State::Flight12Sha384(_) => {
            crate::tls12::flight::ends_record(msg_type)
        }
        #[cfg(feature = "tls12")]
        State::Traffic12 => false,
        State::Failed(_) => false,
    }
}

/// Whether the client takes `message` as a TLS 1.2 `ServerHello`: it
/// offered TLS 1.2, no `HelloRetryRequest` came, and the message has no
/// `supported_versions`; else the TLS 1.3 reader judges it.
fn takes_tls12<V>(state: &State<'_, V>, link: &Link<'_, '_>, message: &[u8]) -> bool {
    let State::Hello(hello) = state else {
        return false;
    };
    hello.hello.config().tls12_offer().is_some()
        && !link.hello_retried
        && sniff(message) == Some(Offered::Tls12)
}

/// Whether the handshake takes a message of `msg_type` in `state`,
/// which the caller checks as soon as the message's header comes (§4).
/// A failed connection answers any message with its error.
pub(super) fn takes<V: ServerCertVerifier>(state: &State<'_, V>, msg_type: u8) -> bool {
    match state {
        State::Hello(_) => msg_type == SERVER_HELLO,
        State::Flight256(flight) => flight.takes(msg_type),
        State::Flight384(flight) => flight.takes(msg_type),
        State::Traffic256(_) | State::Traffic384(_) => {
            msg_type == NEW_SESSION_TICKET || msg_type == KEY_UPDATE
        }
        #[cfg(feature = "tls12")]
        State::Flight12Sha256(flight) => flight.takes(msg_type),
        #[cfg(feature = "tls12")]
        State::Flight12Sha384(flight) => flight.takes(msg_type),
        #[cfg(feature = "tls12")]
        State::Traffic12 => msg_type == crate::tls12::flight::HELLO_REQUEST,
        State::Failed(_) => true,
    }
}

/// Reads one handshake message (header included).
pub(super) fn read<'c, V: ServerCertVerifier>(
    state: &mut State<'c, V>,
    link: &mut Link<'c, '_>,
    message: &[u8],
) -> Result<(), Error> {
    if matches!(state, State::Hello(_)) {
        return read_hello(state, link, message);
    }
    let next = match state {
        State::Hello(_) => return Err(Error::UnexpectedMessage),
        State::Flight256(flight) => read_flight(flight, link, message)?.map(State::Traffic256),
        State::Flight384(flight) => read_flight(flight, link, message)?.map(State::Traffic384),
        State::Traffic256(_) | State::Traffic384(_) => {
            return after_handshake(state, link, message);
        }
        #[cfg(feature = "tls12")]
        State::Flight12Sha256(flight) => {
            handshake12::read(flight, link, message)?.then_some(State::Traffic12)
        }
        #[cfg(feature = "tls12")]
        State::Flight12Sha384(flight) => {
            handshake12::read(flight, link, message)?.then_some(State::Traffic12)
        }
        #[cfg(feature = "tls12")]
        State::Traffic12 => return handshake12::hello_request(link, message),
        State::Failed(error) => return Err(*error),
    };
    // the server's Finished: its application traffic key follows
    if let Some(next) = next {
        *state = next;
    }
    Ok(())
}

/// Reads a TLS 1.2 `ServerHello`, or a TLS 1.3 one or a retry request.
fn read_hello<'c, V: ServerCertVerifier>(
    state: &mut State<'c, V>,
    link: &mut Link<'c, '_>,
    message: &[u8],
) -> Result<(), Error> {
    if takes_tls12(state, link, message) {
        return handshake12::agree(state, link, message);
    }
    let parsed = ServerHelloMessage::parse(message).map_err(|e| match e {
        // after a HelloRetryRequest, a ServerHello without TLS 1.3 in
        // supported_versions changed the version the request selected,
        // an illegal_parameter (§4.1.4)
        Error::ProtocolVersion | Error::Downgrade if link.hello_retried => Error::IllegalParameter,
        other => other,
    })?;
    match parsed {
        ServerHelloMessage::HelloRetryRequest(request) => {
            let State::Hello(hello) = state else {
                return Err(Error::UnexpectedMessage);
            };
            retry(hello, link, &request, message)
        }
        ServerHelloMessage::ServerHello(server_hello) => agree(state, link, &server_hello, message),
    }
}

/// Answers a `HelloRetryRequest` with the dummy `change_cipher_spec` when
/// due and the second `ClientHello` (§4.1.4), and restarts the
/// transcripts from the synthetic `message_hash` (§4.4.1).
fn retry<V>(
    hello: &mut Hello<'_, V>,
    link: &mut Link<'_, '_>,
    request: &HelloRetryRequest<'_>,
    message: &[u8],
) -> Result<(), Error> {
    link.send_ccs_if_due()?;
    let room = link.send.room();
    let (head, body) = room
        .split_first_chunk_mut::<HEADER_LEN>()
        .ok_or(Error::BufferTooSmall)?;
    let len = hello.hello.retry(request, body)?;
    if len > MAX_PLAINTEXT_LEN {
        return Err(Error::MessageTooLong);
    }
    *head = RecordHeader::new(ContentType::Handshake, len)?.encode();
    let second = &body[..len];
    hello.sha256.restart_after_retry();
    hello.sha256.update(message);
    hello.sha256.update(second);
    hello.sha384.restart_after_retry();
    hello.sha384.update(message);
    hello.sha384.update(second);
    link.send.commit(HEADER_LEN + len);
    link.hello_retried = true;
    Ok(())
}

/// Takes the `ServerHello` into a [`ServerFlight`] under the hash of the
/// chosen suite, and switches to the handshake traffic keys.
fn agree<'c, V: ServerCertVerifier>(
    state: &mut State<'c, V>,
    link: &mut Link<'c, '_>,
    server_hello: &ServerHello<'_>,
    message: &[u8],
) -> Result<(), Error> {
    let State::Hello(hello) = mem::replace(state, State::Failed(Error::UnexpectedMessage)) else {
        return Err(Error::UnexpectedMessage);
    };
    let Hello {
        hello,
        mut sha256,
        mut sha384,
        verifier,
        server_name,
        now,
    } = hello;
    let check = ServerCheck::new(verifier, now).with_server_name(server_name);
    *state = match server_hello.cipher_suite().hash_id() {
        HashId::Sha256 => {
            sha256.update(message);
            let flight = ServerFlight::new(&hello, server_hello, sha256, check)?;
            enter_flight(link, &flight);
            State::Flight256(flight)
        }
        HashId::Sha384 => {
            sha384.update(message);
            let flight = ServerFlight::new(&hello, server_hello, sha384, check)?;
            enter_flight(link, &flight);
            State::Flight384(flight)
        }
    };
    Ok(())
}

/// Installs the handshake traffic keys of `flight`.
pub(super) fn enter_flight<H: HashAlgorithm, V: ServerCertVerifier>(
    link: &mut Link<'_, '_>,
    flight: &ServerFlight<'_, H, V>,
) {
    link.rx = Some(Protection::Tls13(
        flight.server_traffic_key().record_cipher(link.cpu),
    ));
    link.tx = Some(Protection::Tls13(
        flight.client_traffic_key().record_cipher(link.cpu),
    ));
    link.suite = Some(flight.suite().cipher_suite());
    link.group = Some(flight.group);
    link.hello_retried = flight.hello_retried;
}

/// Reads a message of the server's flight; after its `Finished`, writes
/// the client's answer, installs the application traffic keys and
/// returns their secrets.
fn read_flight<'c, H: HashAlgorithm, V: ServerCertVerifier>(
    flight: &mut ServerFlight<'c, H, V>,
    link: &mut Link<'c, '_>,
    message: &[u8],
) -> Result<Option<Traffic<H>>, Error> {
    if flight.read(message)? == Progress::More {
        return Ok(None);
    }
    link.send_ccs_if_due()?;
    // an empty Certificate and a Finished take at most 60 bytes, within
    // the smallest record_size_limit (RFC 8449 §4), so one record holds
    // them
    let len = flight.client_flight_len();
    let tx = link.tx.as_mut().ok_or(Error::UnexpectedMessage)?;
    let record = link
        .send
        .room()
        .get_mut(..tx.overhead() + len)
        .ok_or(Error::BufferTooSmall)?;
    let done = flight.finish(&mut record[tx.content_offset()..])?;
    let sealed = tx.protect(ContentType::Handshake, record, len)?;
    link.send.commit(sealed);

    link.alpn = done.alpn();
    link.peer_record_size_limit = done.record_size_limit();
    link.peer_signature_scheme = done.signature_scheme();
    link.max_content = conn::max_content(link.max_send, done.record_size_limit());
    let suite = flight.suite();
    let (client, server, exporter) = done.into_connection_secrets();
    link.rx = Some(Protection::Tls13(
        server.traffic_key(suite).record_cipher(link.cpu),
    ));
    link.tx = Some(Protection::Tls13(
        client.traffic_key(suite).record_cipher(link.cpu),
    ));
    Ok(Some(Traffic {
        suite,
        client,
        server,
        exporter,
    }))
}

/// A message after the handshake (§4.6). A `KeyUpdate` switches the
/// server's key at once and, when asked, writes the client's own and
/// switches that too, or leaves it waiting for room in the send buffer.
fn after_handshake<V>(
    state: &mut State<'_, V>,
    link: &mut Link<'_, '_>,
    message: &[u8],
) -> Result<(), Error> {
    match post_handshake::read(message)? {
        PostHandshake::Ticket => Ok(()),
        PostHandshake::KeyUpdate(requested) => {
            let rx = state
                .next_server_key(link.cpu)
                .ok_or(Error::UnexpectedMessage)?;
            link.rx = Some(rx);
            // the answer goes out now rather than with the client's next
            // application data, since a server may wait for it before
            // writing more (§4.6.3); after close_notify the client sends
            // nothing more
            link.key_update
                .received(requested, link.closing == Closing::Open);
            let cpu = link.cpu;
            link.key_update
                .write(&mut link.send, &mut link.tx, || state.next_client_key(cpu))?;
            Ok(())
        }
    }
}
