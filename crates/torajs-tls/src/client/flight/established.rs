//! [`Established`], what a completed handshake leaves the client with.

use core::fmt;

use super::Negotiated;
use crate::key_schedule::{ApplicationTrafficSecret, HashAlgorithm, MasterSecret, Secret};
use crate::registry::SignatureScheme;

/// The outcome of a handshake, from
/// [`ServerFlight::finish`](super::ServerFlight::finish): the first
/// application traffic secrets of both directions, the exporter and
/// resumption master secrets (§7.1), and what the server settled in its
/// `EncryptedExtensions`.
///
/// The secrets are wiped on drop; `Debug` prints only what was settled.
///
/// [`ServerFlight`](super::ServerFlight)'s example shows a flight up to
/// the server's first message; its [`finish`](super::ServerFlight::finish)
/// after the server's `Finished` gives this value. A caller that drives
/// the record layer itself takes the record keys of both directions from
/// it:
///
/// ```
/// use torajs_crypto::cpu::CpuFeatures;
/// use torajs_crypto::sha2::Sha256;
/// use torajs_tls::client::Established;
/// use torajs_tls::key_schedule::Suite;
/// use torajs_tls::record::RecordCipher;
///
/// /// The client's and the server's record keys under
/// /// TLS_AES_128_GCM_SHA256.
/// fn record_keys(done: Established<'_, Sha256>) -> (RecordCipher, RecordCipher) {
///     let cpu = CpuFeatures::compile_time();
///     let suite = Suite::AES_128_GCM_SHA256;
///     let (client, server) = done.into_traffic_secrets();
///     (
///         client.traffic_key(suite).record_cipher(cpu),
///         server.traffic_key(suite).record_cipher(cpu),
///     )
/// }
/// ```
pub struct Established<'c, H: HashAlgorithm> {
    client_application: ApplicationTrafficSecret<H>,
    server_application: ApplicationTrafficSecret<H>,
    exporter: Secret<H>,
    resumption: Secret<H>,
    negotiated: Negotiated<'c>,
    local_signature_scheme: Option<SignatureScheme>,
    len: usize,
}

impl<'c, H: HashAlgorithm> Established<'c, H> {
    /// `finished_hash` covers the messages up to the server's `Finished`,
    /// `client_hash` up to the client's.
    pub(super) fn new(
        master: &MasterSecret<H>,
        finished_hash: &H::Output,
        client_hash: &H::Output,
        negotiated: Negotiated<'c>,
        local_signature_scheme: Option<SignatureScheme>,
        len: usize,
    ) -> Self {
        Established {
            client_application: master.client_application_traffic_secret(finished_hash),
            server_application: master.server_application_traffic_secret(finished_hash),
            exporter: master.exporter_master_secret(finished_hash),
            resumption: master.resumption_master_secret(client_hash),
            negotiated,
            local_signature_scheme,
            len,
        }
    }

    /// The scheme the client signed its own `CertificateVerify` with
    /// (§4.4.3); `None` when it sent none: the server asked for no
    /// certificate, or the client has no credential.
    #[must_use]
    pub const fn local_signature_scheme(&self) -> Option<SignatureScheme> {
        self.local_signature_scheme
    }

    /// The length of the client's messages written into the buffer.
    #[must_use]
    pub const fn written_len(&self) -> usize {
        self.len
    }

    /// The ALPN protocol the server chose, as listed in the client's
    /// configuration, or `None` when it chose none.
    #[must_use]
    pub const fn alpn(&self) -> Option<&'c [u8]> {
        self.negotiated.alpn
    }

    /// The server's `record_size_limit` (RFC 8449), capped at 2^14 + 1,
    /// when it sent one: the longest `TLSInnerPlaintext` (content, type
    /// byte and padding) the client may protect in one record.
    #[must_use]
    pub const fn record_size_limit(&self) -> Option<u16> {
        self.negotiated.record_size_limit
    }

    /// The signature scheme of the server's `CertificateVerify`.
    #[must_use]
    pub const fn signature_scheme(&self) -> Option<SignatureScheme> {
        self.negotiated.signature_scheme
    }

    /// `client_application_traffic_secret_0`.
    #[must_use]
    pub const fn client_application_traffic_secret(&self) -> &ApplicationTrafficSecret<H> {
        &self.client_application
    }

    /// `server_application_traffic_secret_0`.
    #[must_use]
    pub const fn server_application_traffic_secret(&self) -> &ApplicationTrafficSecret<H> {
        &self.server_application
    }

    /// `exporter_master_secret`.
    #[must_use]
    pub const fn exporter_master_secret(&self) -> &Secret<H> {
        &self.exporter
    }

    /// `resumption_master_secret`.
    #[must_use]
    pub const fn resumption_master_secret(&self) -> &Secret<H> {
        &self.resumption
    }

    /// The client's and the server's application traffic secrets, for
    /// the record keys and the `KeyUpdate` generations of each direction
    /// ([`ApplicationTrafficSecret::next`]). The other secrets are wiped.
    #[must_use]
    pub fn into_traffic_secrets(
        self,
    ) -> (ApplicationTrafficSecret<H>, ApplicationTrafficSecret<H>) {
        (self.client_application, self.server_application)
    }

    /// The application traffic secrets as
    /// [`into_traffic_secrets`](Self::into_traffic_secrets) gives them,
    /// and the exporter master secret.
    pub(crate) fn into_connection_secrets(
        self,
    ) -> (
        ApplicationTrafficSecret<H>,
        ApplicationTrafficSecret<H>,
        Secret<H>,
    ) {
        (
            self.client_application,
            self.server_application,
            self.exporter,
        )
    }
}

impl<H: HashAlgorithm> fmt::Debug for Established<'_, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Established")
            .field("alpn", &self.negotiated.alpn)
            .field("record_size_limit", &self.negotiated.record_size_limit)
            .field("signature_scheme", &self.negotiated.signature_scheme)
            .field("local_signature_scheme", &self.local_signature_scheme)
            .field("len", &self.len)
            .finish_non_exhaustive()
    }
}
