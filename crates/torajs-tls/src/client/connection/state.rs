//! The state of a [`Connection`](super::Connection): one enum for where
//! the handshake stands, and the record keys and flags beside it.

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::sha2::{Sha256, Sha384};
use torajs_x509::{ServerName, UnixTime};

pub(super) use crate::conn::{CCS_RECORD, Closing};

use super::link12::Link12;
use crate::alert::AlertDescription;
use crate::cipher_suite::CipherSuite;
use crate::client::{ClientHello, ServerFlight};
use crate::conn::{DEFAULT_SEND_FRAGMENT, KeyUpdates, Protection, SendBuf};
use crate::error::Error;
use crate::key_schedule::{
    ApplicationTrafficSecret, HashAlgorithm, Secret, Suite, Transcript, export_keying_material,
};
use crate::record::{MAX_PLAINTEXT_LEN, RecordCipher};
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
    /// The TLS 1.2 handshake after the `ServerHello`, under SHA-256.
    #[cfg(feature = "tls12")]
    Flight12Sha256(crate::tls12::flight::Flight12<'c, Sha256, V>),
    /// The TLS 1.2 handshake after the `ServerHello`, under SHA-384.
    #[cfg(feature = "tls12")]
    Flight12Sha384(crate::tls12::flight::Flight12<'c, Sha384, V>),
    /// The TLS 1.2 handshake is complete; the record keys are in the
    /// link and no secret is kept.
    #[cfg(feature = "tls12")]
    Traffic12,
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
            #[cfg(feature = "tls12")]
            State::Flight12Sha256(_) | State::Flight12Sha384(_) => "Flight",
            #[cfg(feature = "tls12")]
            State::Traffic12 => "Traffic",
            State::Failed(_) => "Failed",
        }
    }

    pub(super) const fn is_traffic(&self) -> bool {
        match self {
            State::Traffic256(_) | State::Traffic384(_) => true,
            #[cfg(feature = "tls12")]
            State::Traffic12 => true,
            _ => false,
        }
    }

    /// Before the server's `Finished`.
    pub(super) const fn is_handshaking(&self) -> bool {
        match self {
            State::Hello(_) | State::Flight256(_) | State::Flight384(_) => true,
            #[cfg(feature = "tls12")]
            State::Flight12Sha256(_) | State::Flight12Sha384(_) => true,
            _ => false,
        }
    }

    /// Once the handshake is complete, whether the keys can be replaced
    /// with `KeyUpdate`, which TLS 1.2 does not have.
    pub(super) const fn has_key_update(&self) -> bool {
        matches!(self, State::Traffic256(_) | State::Traffic384(_))
    }

    /// The longest body the handshake lets a message of each type have.
    pub(super) const fn max_body_len(&self) -> fn(u8) -> Option<usize> {
        match self {
            #[cfg(feature = "tls12")]
            State::Flight12Sha256(_) | State::Flight12Sha384(_) | State::Traffic12 => {
                crate::tls12::max_body_len
            }
            _ => crate::conn::max_body_len,
        }
    }

    /// The next generation of the client's application traffic key
    /// (§4.6.3, §7.2); the current secret is wiped.
    pub(super) fn next_client_key(&mut self, cpu: CpuFeatures) -> Option<Protection> {
        match self {
            State::Traffic256(t) => Some(Protection::Tls13(t.next(true, cpu))),
            State::Traffic384(t) => Some(Protection::Tls13(t.next(true, cpu))),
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
    pub(super) fn next_server_key(&mut self, cpu: CpuFeatures) -> Option<Protection> {
        match self {
            State::Traffic256(t) => Some(Protection::Tls13(t.next(false, cpu))),
            State::Traffic384(t) => Some(Protection::Tls13(t.next(false, cpu))),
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

/// How many dummy `change_cipher_spec` records the client drops during
/// the handshake; the next is an `unexpected_message`. A resource bound,
/// not an RFC 8446 rule (§5 only says to drop them): a server sends one,
/// so this stops a peer from keeping the handshake open on records that
/// cost it nothing. BoringSSL takes the same number.
pub(super) const MAX_CCS_RECEIVED: u8 = 32;

/// The dummy `change_cipher_spec` of the middlebox compatibility mode
/// (§D.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ccs {
    /// The mode is off, or the record has been sent.
    Done,
    /// The mode is on and the client's second flight has not started.
    Due,
}

/// Everything beside the state: the send buffer, the record keys of both
/// directions, and what was settled or is still to be sent.
pub(super) struct Link<'c, 'b> {
    pub(super) send: SendBuf<'b>,
    pub(super) rx: Option<Protection>,
    pub(super) tx: Option<Protection>,
    pub(super) cpu: CpuFeatures,
    pub(super) ccs: Ccs,
    /// How many dummy `change_cipher_spec` records came in, at most
    /// [`MAX_CCS_RECEIVED`].
    pub(super) ccs_received: u8,
    pub(super) suite: Option<CipherSuite>,
    pub(super) group: Option<NamedGroup>,
    pub(super) hello_retried: bool,
    pub(super) alpn: Option<&'c [u8]>,
    /// The server's `record_size_limit` (RFC 8449), when it sent one.
    pub(super) peer_record_size_limit: Option<u16>,
    /// The scheme of the server's `CertificateVerify`.
    pub(super) peer_signature_scheme: Option<SignatureScheme>,
    /// The scheme of the client's own `CertificateVerify`, when it sent
    /// one.
    pub(super) local_signature_scheme: Option<SignatureScheme>,
    /// The cap the caller set on the content of the client's records.
    pub(super) max_send: u16,
    /// The longest content of a record the client protects: the cap, and
    /// the server's `record_size_limit` less the content type byte
    /// (RFC 8449 §4) once its `EncryptedExtensions` came.
    pub(super) max_content: usize,
    /// The client's `KeyUpdate` waiting for room, and whether it asked
    /// the server for one.
    pub(super) key_update: KeyUpdates,
    pub(super) peer_closed: bool,
    /// What TLS 1.2 adds: nothing, and no bytes, without the feature.
    pub(super) tls12: Link12,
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
            ccs_received: 0,
            suite: None,
            group: None,
            hello_retried: false,
            alpn: None,
            peer_record_size_limit: None,
            peer_signature_scheme: None,
            local_signature_scheme: None,
            max_send: DEFAULT_SEND_FRAGMENT,
            max_content: MAX_PLAINTEXT_LEN,
            key_update: KeyUpdates::new(),
            peer_closed: false,
            tls12: Link12::new(),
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
