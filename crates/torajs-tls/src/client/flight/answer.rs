//! The client's answer to a complete server flight: its `Certificate`,
//! when one was requested, the `CertificateVerify` of a client with a
//! credential, and its `Finished` (§4.4.2–§4.4.4).

use super::{Established, FINISHED, ServerFlight, Step};
use crate::client::ServerCertVerifier;
use crate::codec::Writer;
use crate::error::Error;
use crate::key_schedule::HashAlgorithm;

impl<'c, H: HashAlgorithm, V: ServerCertVerifier> ServerFlight<'c, H, V> {
    /// The room [`finish`](Self::finish) needs: the client's `Finished`,
    /// after an empty `Certificate` when the server sent a
    /// `CertificateRequest`. For a client that answers the request with
    /// its credential this is the most its `Certificate`,
    /// `CertificateVerify` and `Finished` take, an ECDSA signature
    /// having no fixed length; [`Established::written_len`] tells what
    /// was written.
    #[must_use]
    pub fn client_flight_len(&self) -> usize {
        self.client_cert.max_len() + 4 + H::OUTPUT_LEN
    }

    /// The server's `record_size_limit`, once its `EncryptedExtensions`
    /// are read.
    pub(in crate::client) const fn peer_record_size_limit(&self) -> Option<u16> {
        self.negotiated.record_size_limit
    }

    /// Whether the client's answer carries its certificate chain and a
    /// `CertificateVerify`.
    pub(in crate::client) const fn signs(&self) -> bool {
        self.client_cert.scheme().is_some()
    }

    /// Once the server's flight is complete, writes the client's answer
    /// as handshake messages at the start of `out`. When the server sent
    /// a `CertificateRequest`: from a client without a credential, an
    /// empty `Certificate` with an empty `certificate_request_context`
    /// (§4.4.2), the eight bytes `0b 00 00 04 00 00 00 00`; from a
    /// client made with
    /// [`ClientHello::with_credential`](crate::client::ClientHello::with_credential),
    /// a `Certificate` with the same empty context and the credential's
    /// chain, no entry with extensions, then a `CertificateVerify` over
    /// the transcript so far (§4.4.3). Then, always, its `Finished`
    /// (§4.4.4). They go out under
    /// [`client_traffic_key`](Self::client_traffic_key), split into
    /// records no longer than the server's
    /// [`Established::record_size_limit`] allows, like every record the
    /// client protects after the server's `EncryptedExtensions` (RFC 8449
    /// §4).
    ///
    /// Returns the application traffic secrets, the exporter and
    /// resumption master secrets (§7.1), what the server settled, and the
    /// length written.
    ///
    /// # Errors
    ///
    /// [`Error::UnexpectedMessage`] before the server's `Finished`, or
    /// when called again; [`Error::BufferTooSmall`] when `out` is shorter
    /// than [`client_flight_len`](Self::client_flight_len), which leaves
    /// the flight as it was; [`Error::SigningFailed`] when the
    /// credential's key cannot sign, which ends the handshake.
    pub fn finish(&mut self, out: &mut [u8]) -> Result<Established<'c, H>, Error> {
        if !matches!(self.step, Step::Complete) {
            return Err(Error::UnexpectedMessage);
        }
        let len = self.client_flight_len();
        let out = out.get_mut(..len).ok_or(Error::BufferTooSmall)?;
        let handshake = self.handshake.take().ok_or(Error::UnexpectedMessage)?;
        self.step = Step::Answered;

        let master = handshake.into_master_secret();
        let finished_hash = self.transcript.hash();
        let mut w = Writer::new(out);
        self.client_cert.write(&mut w, &mut self.transcript)?;
        let start = w.len();
        let verify_data = self
            .client_secret
            .finished_key()
            .verify_data(&self.transcript.hash());
        w.put_u8(FINISHED)?;
        w.put_u24_prefixed(|w| w.put_bytes(verify_data.as_ref()))?;
        self.transcript.update(&w.written()[start..]);

        Ok(Established::new(
            &master,
            &finished_hash,
            &self.transcript.hash(),
            self.negotiated,
            self.client_cert.scheme(),
            w.len(),
        ))
    }
}
