//! The server's answers to a `ClientHello`: a `HelloRetryRequest`
//! (§4.1.4), or its `ServerHello` and encrypted flight (§4.1.3, §4.3,
//! §4.4).

use core::mem;

use torajs_crypto::sha2::{Sha256, Sha384};

use super::flight::{self, Flight};
use super::state::{AwaitFinished, Link, MAX_EARLY_DATA_SKIPPED, Retried, State, Traffic};
use crate::cipher_suite::{CipherSuite, HashId};
use crate::client::{MAX_RECORD_SIZE_LIMIT, RANDOM_LEN};
use crate::codec::Writer;
use crate::conn::CCS_RECORD;
use crate::error::Error;
use crate::key_schedule::{EarlySecret, HashAlgorithm, Suite, Transcript};
use crate::record::{ContentType, HEADER_LEN, MAX_PLAINTEXT_LEN, RecordHeader};
use crate::registry::{NamedGroup, SignatureScheme};
use crate::server::Credential;
use crate::server::client_auth::sealed::{Hook, Running};
use crate::server::client_hello::ClientHello;
use crate::server::key_exchange;
use crate::server::messages::{self, Answers, Hello};
use crate::server::negotiate::{self, KeyChoice};

/// What the server settled from a `ClientHello`, besides the key share.
struct Choice<'c> {
    /// The credential the server authenticates with, and its index in
    /// the configuration.
    credential: Credential<'c>,
    index: usize,
    scheme: SignatureScheme,
    alpn: Option<&'c [u8]>,
}

/// Reads a `ClientHello`, the first or the one after a
/// `HelloRetryRequest`, and writes the server's answer.
pub(super) fn client_hello(
    state: &mut State,
    link: &mut Link<'_, '_>,
    auth: &mut dyn Hook,
    message: &[u8],
) -> Result<(), Error> {
    let hello = ClientHello::parse(message)?;
    if matches!(state, State::Hello) && hello.early_data() {
        // the server accepts no 0-RTT data and skips what follows (§4.2.10)
        link.skip_early = Some(MAX_EARLY_DATA_SKIPPED);
    }
    *state = match mem::replace(state, State::Failed(Error::UnexpectedMessage)) {
        State::Hello => first(link, auth, &hello, message)?,
        State::Retried256(r) => {
            let answered = second(r, link, auth, &hello, message)?;
            await256(auth, answered)
        }
        State::Retried384(r) => {
            let answered = second(r, link, auth, &hello, message)?;
            await384(auth, answered)
        }
        _ => return Err(Error::UnexpectedMessage),
    };
    Ok(())
}

/// The server's flight went out: what it keeps until the client's
/// `Finished`, and the transcript after the flight when it asked for a
/// client certificate.
type Answered<H> = (AwaitFinished<H>, Option<Transcript<H>>);

/// The state after the server's flight under SHA-256: waiting for the
/// client's certificate when one was asked for, which then takes the
/// transcript, else for its `Finished`.
fn await256(auth: &mut dyn Hook, (awaited, transcript): Answered<Sha256>) -> State {
    match transcript {
        Some(t) => {
            auth.begin(Running::Sha256(t));
            State::ClientAuth256(awaited)
        }
        None => State::Finished256(awaited),
    }
}

/// As [`await256`], under SHA-384.
fn await384(auth: &mut dyn Hook, (awaited, transcript): Answered<Sha384>) -> State {
    match transcript {
        Some(t) => {
            auth.begin(Running::Sha384(t));
            State::ClientAuth384(awaited)
        }
        None => State::Finished384(awaited),
    }
}

fn choose<'c>(link: &Link<'c, '_>, hello: &ClientHello<'_>) -> Result<Choice<'c>, Error> {
    let (index, credential, scheme) = negotiate::credential(&link.config, hello)?;
    Ok(Choice {
        credential,
        index,
        scheme,
        alpn: negotiate::alpn(&link.config, hello)?,
    })
}

/// The first `ClientHello`: the server's flight when the client sent a
/// usable key share, else a `HelloRetryRequest`.
fn first(
    link: &mut Link<'_, '_>,
    auth: &mut dyn Hook,
    hello: &ClientHello<'_>,
    message: &[u8],
) -> Result<State, Error> {
    let suite = negotiate::suite(&link.config, hello)?;
    let choice = choose(link, hello)?;
    let key = negotiate::key(&link.config, hello)?;
    Ok(match (key, suite.hash_id()) {
        (KeyChoice::Share(group, peer), HashId::Sha256) => {
            let mut transcript = Transcript::<Sha256>::new();
            transcript.update(message);
            let suite = suite_of(suite)?;
            let answered = respond(link, auth, transcript, suite, hello, &choice, group, peer)?;
            await256(auth, answered)
        }
        (KeyChoice::Share(group, peer), HashId::Sha384) => {
            let mut transcript = Transcript::<Sha384>::new();
            transcript.update(message);
            let suite = suite_of(suite)?;
            let answered = respond(link, auth, transcript, suite, hello, &choice, group, peer)?;
            await384(auth, answered)
        }
        (KeyChoice::Retry(group), HashId::Sha256) => {
            State::Retried256(retry(link, suite_of(suite)?, group, hello, message)?)
        }
        (KeyChoice::Retry(group), HashId::Sha384) => {
            State::Retried384(retry(link, suite_of(suite)?, group, hello, message)?)
        }
    })
}

fn suite_of<H: HashAlgorithm>(suite: CipherSuite) -> Result<Suite<H>, Error> {
    Suite::from_cipher_suite(suite).ok_or(Error::HashMismatch)
}

/// Writes a `HelloRetryRequest` for `group` (§4.1.4), after which the
/// transcript starts from the synthetic `message_hash` (§4.4.1).
fn retry<H: HashAlgorithm>(
    link: &mut Link<'_, '_>,
    suite: Suite<H>,
    group: NamedGroup,
    hello: &ClientHello<'_>,
    message: &[u8],
) -> Result<Retried<H>, Error> {
    let mut transcript = Transcript::<H>::after_retry(message);
    let request = Hello {
        random: None,
        session_id: hello.session_id,
        suite: suite.cipher_suite(),
        group,
        public: None,
    };
    let room = link.send.room();
    let mut len = plain_record(room, &mut transcript, |w| {
        messages::server_hello(w, &request)
    })?;
    len += compat_ccs(&mut link.ccs_sent, &mut room[len..])?;
    link.send.commit(len);
    link.hello_retried = true;
    link.suite = Some(suite.cipher_suite());
    let mut session_id = [0; RANDOM_LEN];
    // parse refuses a longer legacy_session_id
    session_id[..hello.session_id.len()].copy_from_slice(hello.session_id);
    Ok(Retried {
        suite,
        group,
        transcript,
        session_id,
        session_id_len: hello.session_id.len(),
    })
}

/// The second `ClientHello`: it must repeat the first one's
/// `legacy_session_id`, offer the suite the `HelloRetryRequest` chose and
/// hold exactly one key share, in the group it asked for (§4.1.2,
/// §4.2.8), and no `early_data` (§4.2.10). No 0-RTT record follows it.
fn second<H: HashAlgorithm>(
    retried: Retried<H>,
    link: &mut Link<'_, '_>,
    auth: &dyn Hook,
    hello: &ClientHello<'_>,
    message: &[u8],
) -> Result<Answered<H>, Error> {
    if hello.session_id != retried.session_id() {
        return Err(Error::IllegalParameter);
    }
    let Retried {
        suite,
        group,
        mut transcript,
        ..
    } = retried;
    if !hello.offers_suite(suite.cipher_suite().code()) || hello.early_data() {
        return Err(Error::IllegalParameter);
    }
    let peer = hello.key_share(group).ok_or(Error::IllegalParameter)?;
    if hello.key_share_count() != 1 {
        return Err(Error::IllegalParameter);
    }
    let choice = choose(link, hello)?;
    link.skip_early = None;
    transcript.update(message);
    respond(link, auth, transcript, suite, hello, &choice, group, peer)
}

/// Writes the `ServerHello` in a record of its own, the dummy
/// `change_cipher_spec` when due, and the server's flight under its
/// handshake traffic key, with a `CertificateRequest` when `auth` asks
/// for one; installs the server's application traffic key and the
/// client's handshake traffic key.
// the parts of one answer, each from a different step of the handshake
#[allow(clippy::too_many_arguments)]
fn respond<'c, H: HashAlgorithm>(
    link: &mut Link<'c, '_>,
    auth: &dyn Hook,
    mut transcript: Transcript<H>,
    suite: Suite<H>,
    hello: &ClientHello<'_>,
    choice: &Choice<'c>,
    group: NamedGroup,
    peer: &[u8],
) -> Result<Answered<H>, Error> {
    let mut random = [0u8; 32];
    link.drbg.fill_bytes(&mut random);
    let (public, shared) = key_exchange::agree(group, peer, &mut link.drbg)?;
    if let Some(limit) = hello.record_size_limit() {
        // the longest TLSInnerPlaintext the client takes, less the type
        link.max_content = usize::from(limit.min(MAX_RECORD_SIZE_LIMIT)) - 1;
    }
    let server_hello = Hello {
        random: Some(&random),
        session_id: hello.session_id,
        suite: suite.cipher_suite(),
        group,
        public: Some(public.as_bytes()),
    };

    let room = link.send.room();
    let mut len = plain_record(room, &mut transcript, |w| {
        messages::server_hello(w, &server_hello)
    })?;
    len += compat_ccs(&mut link.ccs_sent, &mut room[len..])?;

    let handshake = EarlySecret::<H>::new().into_handshake_secret(shared.as_bytes());
    let hello_hash = transcript.hash();
    let client_hs = handshake.client_handshake_traffic_secret(&hello_hash);
    let server_hs = handshake.server_handshake_traffic_secret(&hello_hash);
    let mut tx = server_hs.traffic_key(suite).record_cipher(link.cpu);
    let flight = Flight {
        credential: &choice.credential,
        scheme: choice.scheme,
        answers: Answers {
            server_name: hello.server_name().is_some(),
            alpn: choice.alpn,
            record_size_limit: hello.record_size_limit().is_some(),
            groups: Some(link.config.groups()).filter(|g| g.first() != Some(&group)),
        },
        finished_key: server_hs.finished_key(),
    };
    len += flight::write(
        &mut room[len..],
        &mut tx,
        link.max_content,
        &mut transcript,
        &flight,
        auth,
        &mut link.drbg,
    )?;

    let master = handshake.into_master_secret();
    let finished_hash = transcript.hash();
    let traffic = Traffic {
        suite,
        client: master.client_application_traffic_secret(&finished_hash),
        server: master.server_application_traffic_secret(&finished_hash),
        exporter: master.exporter_master_secret(&finished_hash),
    };
    link.send.commit(len);
    link.tx = Some(traffic.server.traffic_key(suite).record_cipher(link.cpu));
    link.rx = Some(client_hs.traffic_key(suite).record_cipher(link.cpu));
    settle(link, hello, choice, suite.cipher_suite(), group);
    let awaited = AwaitFinished {
        finished_key: client_hs.finished_key(),
        finished_hash,
        traffic,
    };
    Ok((awaited, (auth.request_len() != 0).then_some(transcript)))
}

/// Keeps what the handshake settled, for the accessors.
fn settle<'c>(
    link: &mut Link<'c, '_>,
    hello: &ClientHello<'_>,
    choice: &Choice<'c>,
    suite: CipherSuite,
    group: NamedGroup,
) {
    link.suite = Some(suite);
    link.group = Some(group);
    link.credential = Some(choice.index);
    link.signature_scheme = Some(choice.scheme);
    link.peer_record_size_limit = hello.record_size_limit();
    if let Some(name) = hello.server_name() {
        // a DnsName is at most MAX_NAME_LEN bytes, the array's length
        link.server_name[..name.len()].copy_from_slice(name.as_bytes());
        link.server_name_len = name.len();
    }
    link.alpn = choice.alpn;
}

/// Writes one handshake message as an unprotected record at the start
/// of `room`, adds it to `transcript`, and returns the record's length.
fn plain_record<H: HashAlgorithm>(
    room: &mut [u8],
    transcript: &mut Transcript<H>,
    message: impl FnOnce(&mut Writer<'_>) -> Result<(), Error>,
) -> Result<usize, Error> {
    let (head, body) = room
        .split_first_chunk_mut::<HEADER_LEN>()
        .ok_or(Error::BufferTooSmall)?;
    let mut w = Writer::new(body);
    message(&mut w)?;
    let len = w.len();
    if len > MAX_PLAINTEXT_LEN {
        return Err(Error::MessageTooLong);
    }
    *head = RecordHeader::new(ContentType::Handshake, len)?.encode();
    transcript.update(&body[..len]);
    Ok(HEADER_LEN + len)
}

/// Writes the dummy `change_cipher_spec` right after the server's first
/// handshake message, whatever the client's `legacy_session_id`: §D.4
/// lets either side send it during the handshake, and §5 has the client
/// drop it, so it costs six bytes and keeps middleboxes that expect it
/// from cutting the connection.
fn compat_ccs(sent: &mut bool, room: &mut [u8]) -> Result<usize, Error> {
    if *sent {
        return Ok(0);
    }
    room.get_mut(..CCS_RECORD.len())
        .ok_or(Error::BufferTooSmall)?
        .copy_from_slice(&CCS_RECORD);
    *sent = true;
    Ok(CCS_RECORD.len())
}
