//! The server's encrypted flight: `EncryptedExtensions`, a
//! `CertificateRequest` when the server asks for a client certificate,
//! `Certificate`, `CertificateVerify` and `Finished` (§4.3, §4.4),
//! written and protected in the send buffer.

use torajs_crypto::aead::TAG_LEN;

use crate::codec::Writer;
use crate::conn::cert_verify::{SignedContent, Signer};
use crate::error::Error;
use crate::key_schedule::{FinishedKey, HashAlgorithm, Transcript};
use crate::record::{ContentType, HEADER_LEN, RecordCipher};
use crate::registry::SignatureScheme;
use crate::server::ServerConfig;
use crate::server::client_auth::sealed::Hook;
use crate::server::messages::{self, Answers};
use crate::server::rng::Drbg;
use crate::server::signing_key::MAX_SIGNATURE_LEN;

/// Longest `EncryptedExtensions`: its header and block length, an empty
/// `server_name`, an ALPN answer of a 255-byte name, and a
/// `record_size_limit`.
const MAX_ENCRYPTED_EXTENSIONS_LEN: usize = 4 + 2 + 4 + (4 + 2 + 1 + 255) + (4 + 2);

/// What the flight carries.
pub(super) struct Flight<'a, 'c, H: HashAlgorithm> {
    pub(super) config: &'a ServerConfig<'c>,
    pub(super) scheme: SignatureScheme,
    pub(super) answers: Answers<'c>,
    /// The server's `Finished` key.
    pub(super) finished_key: FinishedKey<H>,
}

/// Writes the flight at the start of `out` as handshake records of at
/// most `max_content` bytes of content each, protected under `tx`, and
/// adds every message to `transcript`; returns the length written.
///
/// The messages are first written in the clear at the end of `out`, then
/// moved forward record by record and protected in place: a record
/// takes `HEADER_LEN + 1 + TAG_LEN` bytes more than its content, so with
/// that much room per record ahead of the messages, a record never
/// reaches content not yet moved.
pub(super) fn write<H: HashAlgorithm>(
    out: &mut [u8],
    tx: &mut RecordCipher,
    max_content: usize,
    transcript: &mut Transcript<H>,
    flight: &Flight<'_, '_, H>,
    auth: &dyn Hook,
    drbg: &mut Drbg,
) -> Result<usize, Error> {
    let key = flight.config.key();
    let chain = flight.config.certificate_chain();
    let request_len = auth.request_len();
    let most = MAX_ENCRYPTED_EXTENSIONS_LEN
        + request_len
        + messages::certificate_len(chain)
        + (4 + 2 + 2 + key.max_signature_len())
        + (4 + H::OUTPUT_LEN);
    let overhead = HEADER_LEN + 1 + TAG_LEN;
    let need = most + most.div_ceil(max_content) * overhead;
    let start = out.len().checked_sub(need).ok_or(Error::BufferTooSmall)? + (need - most);

    let mut w = Writer::new(&mut out[start..]);
    let mut mark = 0;
    let mut take = |w: &Writer<'_>, transcript: &mut Transcript<H>| {
        transcript.update(&w.written()[mark..]);
        mark = w.len();
    };
    messages::encrypted_extensions(&mut w, &flight.answers)?;
    take(&w, transcript);
    if request_len != 0 {
        auth.write_request(&mut w)?;
        take(&w, transcript);
    }
    messages::certificate(&mut w, chain)?;
    take(&w, transcript);

    let signed = SignedContent::new(Signer::Server, transcript.hash().as_ref());
    let mut signature = [0u8; MAX_SIGNATURE_LEN];
    let sig_len = key.sign(flight.scheme, signed.as_bytes(), drbg, &mut signature)?;
    messages::certificate_verify(&mut w, flight.scheme, &signature[..sig_len])?;
    take(&w, transcript);

    let verify_data = flight.finished_key.verify_data(&transcript.hash());
    messages::finished(&mut w, verify_data.as_ref())?;
    take(&w, transcript);
    let len = w.len();

    let (mut read, mut written) = (start, 0);
    while read < start + len {
        let content = max_content.min(start + len - read);
        out.copy_within(read..read + content, written + HEADER_LEN);
        written += tx.seal(ContentType::Handshake, &mut out[written..], content, 0)?;
        read += content;
    }
    Ok(written)
}
