//! The state of a [`Connection`](super::Connection): one enum for where
//! the handshake stands, and the record keys and flags beside it.

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::sha2::{Sha256, Sha384};
use torajs_x509::{ServerName, UnixTime};

use super::buffers::SendBuf;
use crate::alert::AlertDescription;
use crate::cipher_suite::CipherSuite;
use crate::client::{ClientHello, ServerFlight};
use crate::error::Error;
use crate::key_schedule::{
    ApplicationTrafficSecret, HashAlgorithm, Secret, Suite, Transcript, export_keying_material,
};
use crate::record::{AeadAlgorithm, MAX_PLAINTEXT_LEN, RecordCipher};
use crate::registry::{NamedGroup, SignatureScheme};

/// Where the connection stands. The hash of the key schedule is known
/// from the `ServerHello` on, so each later stage has a variant per hash.
// the connection lives where the caller puts it, without an allocator,
// so the large variants cannot be boxed
#[allow(clippy::large_enum_variant)]
pub(super) enum State<'c, V> {
    /// The `ClientHello` is out; a `ServerHello` or `HelloRetryRequest`
    /// is expected.
    Hello(Hello<'c, V>),
    /// The server's encrypted flight, under SHA-256.
    Flight256(ServerFlight<'c, Sha256, V>),
    /// The server's encrypted flight, under SHA-384.
    Flight384(ServerFlight<'c, Sha384, V>),
    /// The handshake is complete, under SHA-256.
    Traffic256(Traffic<Sha256>),
    /// The handshake is complete, under SHA-384.
    Traffic384(Traffic<Sha384>),
    /// The connection failed; nothing more is read or written but the
    /// alert for the error.
    Failed(Error),
}

impl<V> State<'_, V> {
    pub(super) const fn name(&self) -> &'static str {
        match self {
            State::Hello(_) => "Hello",
            State::Flight256(_) | State::Flight384(_) => "Flight",
            State::Traffic256(_) | State::Traffic384(_) => "Traffic",
            State::Failed(_) => "Failed",
        }
    }

    pub(super) const fn is_traffic(&self) -> bool {
        matches!(self, State::Traffic256(_) | State::Traffic384(_))
    }

    /// Before the server's `Finished`: when a dummy `change_cipher_spec`
    /// may arrive (§5).
    pub(super) const fn is_handshaking(&self) -> bool {
        matches!(
            self,
            State::Hello(_) | State::Flight256(_) | State::Flight384(_)
        )
    }

    /// The next generation of the client's application traffic key
    /// (§4.6.3, §7.2); the current secret is wiped.
    pub(super) fn next_client_key(&mut self, cpu: CpuFeatures) -> Option<RecordCipher> {
        match self {
            State::Traffic256(t) => Some(t.next(true, cpu)),
            State::Traffic384(t) => Some(t.next(true, cpu)),
            _ => None,
        }
    }

    /// `TLS-Exporter(label, context, out.len())` (§7.5), once the
    /// handshake is complete.
    pub(super) fn export(&self, label: &[u8], context: &[u8], out: &mut [u8]) -> Result<(), Error> {
        match self {
            State::Traffic256(t) => export_keying_material(&t.exporter, label, context, out),
            State::Traffic384(t) => export_keying_material(&t.exporter, label, context, out),
            _ => Err(Error::InvalidCall),
        }
    }

    /// The next generation of the server's application traffic key.
    pub(super) fn next_server_key(&mut self, cpu: CpuFeatures) -> Option<RecordCipher> {
        match self {
            State::Traffic256(t) => Some(t.next(false, cpu)),
            State::Traffic384(t) => Some(t.next(false, cpu)),
            _ => None,
        }
    }
}

/// What the client keeps while it waits for the server's hello: its
/// `ClientHello`, the transcript under both hashes, since the suite is
/// not chosen yet, and what checks the server's certificate.
pub(super) struct Hello<'c, V> {
    pub(super) hello: ClientHello<'c>,
    pub(super) sha256: Transcript<Sha256>,
    pub(super) sha384: Transcript<Sha384>,
    pub(super) verifier: V,
    pub(super) server_name: ServerName<'c>,
    pub(super) now: UnixTime,
}

/// The application traffic secrets of both directions, kept for their
/// next generations, and the exporter master secret (§7.5).
pub(super) struct Traffic<H: HashAlgorithm> {
    pub(super) suite: Suite<H>,
    pub(super) client: ApplicationTrafficSecret<H>,
    pub(super) server: ApplicationTrafficSecret<H>,
    pub(super) exporter: Secret<H>,
}

impl<H: HashAlgorithm> Traffic<H> {
    fn next(&mut self, client: bool, cpu: CpuFeatures) -> RecordCipher {
        let secret = if client {
            &mut self.client
        } else {
            &mut self.server
        };
        secret.advance();
        secret.traffic_key(self.suite).record_cipher(cpu)
    }
}

/// The dummy `change_cipher_spec` of the middlebox compatibility mode
/// (§D.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ccs {
    /// The mode is off, or the record has been sent.
    Done,
    /// The mode is on and the client's second flight has not started.
    Due,
}

/// The client's `close_notify` (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Closing {
    Open,
    /// Asked for, not written yet.
    Due,
    Sent,
}

/// The unprotected `change_cipher_spec` record: type 20, version 0x0303,
/// length 1, the byte 1.
pub(super) const CCS_RECORD: [u8; 6] = [20, 3, 3, 0, 1, 1];

/// Everything beside the state: the send buffer, the record keys of both
/// directions, and what was settled or is still to be sent.
pub(super) struct Link<'c, 'b> {
    pub(super) send: SendBuf<'b>,
    pub(super) rx: Option<RecordCipher>,
    pub(super) tx: Option<RecordCipher>,
    pub(super) cpu: CpuFeatures,
    pub(super) ccs: Ccs,
    pub(super) suite: Option<CipherSuite>,
    pub(super) group: Option<NamedGroup>,
    pub(super) hello_retried: bool,
    pub(super) alpn: Option<&'c [u8]>,
    /// The server's `record_size_limit` (RFC 8449), when it sent one.
    pub(super) peer_record_size_limit: Option<u16>,
    /// The scheme of the server's `CertificateVerify`.
    pub(super) peer_signature_scheme: Option<SignatureScheme>,
    /// The longest content of a record the client protects: the server's
    /// `record_size_limit` less the content type byte (RFC 8449 §4).
    pub(super) max_content: usize,
    /// A `KeyUpdate` to send; `true` when it asks the server for one.
    pub(super) key_update: Option<bool>,
    /// The server asked for a `KeyUpdate`, which the client owes before
    /// its next application data (§4.6.3).
    pub(super) answer_due: bool,
    /// The client asked the server to update the key it sends under.
    pub(super) rx_update_requested: bool,
    pub(super) peer_closed: bool,
    pub(super) closing: Closing,
    /// The alert for the error that failed the connection, not sent yet.
    pub(super) alert_due: Option<AlertDescription>,
    /// The room [`write_plain`](super::Connection::write_plain) offered.
    pub(super) offer: Option<usize>,
}

impl<'b> Link<'_, 'b> {
    pub(super) fn new(send: SendBuf<'b>, cpu: CpuFeatures, compatibility: bool) -> Self {
        Link {
            send,
            rx: None,
            tx: None,
            cpu,
            ccs: if compatibility { Ccs::Due } else { Ccs::Done },
            suite: None,
            group: None,
            hello_retried: false,
            alpn: None,
            peer_record_size_limit: None,
            peer_signature_scheme: None,
            max_content: MAX_PLAINTEXT_LEN,
            key_update: None,
            answer_due: false,
            rx_update_requested: false,
            peer_closed: false,
            closing: Closing::Open,
            alert_due: None,
            offer: None,
        }
    }

    /// Writes the dummy `change_cipher_spec` when it is due: right before
    /// the client's second flight, a second `ClientHello` or its
    /// `Finished` (§D.4), or before an alert under the handshake key that
    /// comes first.
    pub(super) fn send_ccs_if_due(&mut self) -> Result<(), Error> {
        if self.ccs == Ccs::Due {
            let room = self.send.room();
            room.get_mut(..CCS_RECORD.len())
                .ok_or(Error::BufferTooSmall)?
                .copy_from_slice(&CCS_RECORD);
            self.send.commit(CCS_RECORD.len());
            self.ccs = Ccs::Done;
        }
        Ok(())
    }
}

/// Whether a key that has protected `seq` records must be replaced before
/// the next one: §5.5 allows 2^24.5 full-size records under one AES-GCM
/// key, taken here as 2^24; ChaCha20-Poly1305 is limited only by the
/// sequence number, of which 2^64 - 1 is never used (§5.3). The last
/// record under a key is the `KeyUpdate` that replaces it.
pub(super) fn key_worn_out(cipher: &RecordCipher, aead: AeadAlgorithm) -> bool {
    let limit = match aead {
        AeadAlgorithm::Aes128Gcm | AeadAlgorithm::Aes256Gcm => 1 << 24,
        AeadAlgorithm::ChaCha20Poly1305 => u64::MAX,
    };
    cipher.sequence_number() >= limit - 1
}
