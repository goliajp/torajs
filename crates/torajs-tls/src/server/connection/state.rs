//! The state of a server [`Connection`](super::Connection): one enum for
//! where the handshake stands, and the record keys and flags beside it.

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::sha2::{Sha256, Sha384};

use super::super::ServerConfig;
use super::super::rng::Drbg;
use crate::alert::AlertDescription;
use crate::cipher_suite::CipherSuite;
use crate::client::{MAX_NAME_LEN, RANDOM_LEN};
use crate::conn::{Closing, DEFAULT_SEND_FRAGMENT, KeyUpdates, SendBuf};
use crate::error::Error;
use crate::key_schedule::{
    ApplicationTrafficSecret, FinishedKey, HashAlgorithm, Secret, Suite, Transcript,
    export_keying_material,
};
use crate::record::{MAX_PLAINTEXT_LEN, RecordCipher};
use crate::registry::{NamedGroup, SignatureScheme};
use crate::server::client_hello::ClientHello;

/// Where the connection stands. The hash of the key schedule is known
/// once the suite is chosen, so each later stage has a variant per hash.
// the connection lives where the caller puts it, without an allocator,
// so the large variants cannot be boxed
#[allow(clippy::large_enum_variant)]
pub(super) enum State {
    /// No `ClientHello` yet.
    Hello,
    /// A `HelloRetryRequest` went out; the second `ClientHello` is
    /// expected, under SHA-256 or SHA-384.
    Retried256(Retried<Sha256>),
    Retried384(Retried<Sha384>),
    /// The server's flight went out with a `CertificateRequest`; the
    /// client's `Certificate`, and `CertificateVerify` when it sends a
    /// certificate, are expected before its `Finished`. How far they came
    /// is the connection's client authentication to tell.
    ClientAuth256(AwaitFinished<Sha256>),
    ClientAuth384(AwaitFinished<Sha384>),
    /// The server's flight went out; the client's `Finished` is expected.
    Finished256(AwaitFinished<Sha256>),
    Finished384(AwaitFinished<Sha384>),
    /// The handshake is complete.
    Traffic256(Traffic<Sha256>),
    Traffic384(Traffic<Sha384>),
    /// The connection failed; nothing more is read or written but the
    /// alert for the error.
    Failed(Error),
}

impl State {
    pub(super) const fn name(&self) -> &'static str {
        match self {
            State::Hello => "Hello",
            State::Retried256(_) | State::Retried384(_) => "Retried",
            State::ClientAuth256(_) | State::ClientAuth384(_) => "ClientAuth",
            State::Finished256(_) | State::Finished384(_) => "Finished",
            State::Traffic256(_) | State::Traffic384(_) => "Traffic",
            State::Failed(_) => "Failed",
        }
    }

    pub(super) const fn is_traffic(&self) -> bool {
        matches!(self, State::Traffic256(_) | State::Traffic384(_))
    }

    pub(super) const fn is_handshaking(&self) -> bool {
        matches!(
            self,
            State::Hello
                | State::Retried256(_)
                | State::Retried384(_)
                | State::ClientAuth256(_)
                | State::ClientAuth384(_)
                | State::Finished256(_)
                | State::Finished384(_)
        )
    }

    /// After the first `ClientHello` and before the client's `Finished`:
    /// when a dummy `change_cipher_spec` may arrive (§5).
    pub(super) const fn takes_ccs(&self) -> bool {
        matches!(
            self,
            State::Retried256(_)
                | State::Retried384(_)
                | State::ClientAuth256(_)
                | State::ClientAuth384(_)
                | State::Finished256(_)
                | State::Finished384(_)
        )
    }

    /// The next generation of the key the server sends under (§4.6.3,
    /// §7.2); `client` for the one it receives under.
    pub(super) fn next_key(&mut self, client: bool, cpu: CpuFeatures) -> Option<RecordCipher> {
        match self {
            State::Traffic256(t) => Some(t.next(client, cpu)),
            State::Traffic384(t) => Some(t.next(client, cpu)),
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
}

/// What the server keeps between its `HelloRetryRequest` and the second
/// `ClientHello`: the suite and group it asked for, and the transcript
/// from the synthetic `message_hash` on (§4.4.1).
pub(super) struct Retried<H: HashAlgorithm> {
    pub(super) suite: Suite<H>,
    pub(super) group: NamedGroup,
    pub(super) transcript: Transcript<H>,
    /// The first `ClientHello`'s `legacy_session_id`, which the second
    /// must repeat (§4.1.2).
    pub(super) session_id: [u8; RANDOM_LEN],
    pub(super) session_id_len: usize,
}

impl<H: HashAlgorithm> Retried<H> {
    pub(super) fn session_id(&self) -> &[u8] {
        &self.session_id[..self.session_id_len]
    }
}

/// What the server keeps until the client's `Finished`: the key that
/// checks it and the transcript hash it covers (up to the server's
/// `Finished`, or up to the client's `CertificateVerify` or `Certificate`
/// once client authentication hands it over), and the application
/// secrets already derived, which depend on the transcript up to the
/// server's `Finished` only (§7.1).
pub(super) struct AwaitFinished<H: HashAlgorithm> {
    pub(super) finished_key: FinishedKey<H>,
    pub(super) finished_hash: H::Output,
    pub(super) traffic: Traffic<H>,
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

/// How many bytes of 0-RTT records the server skips at most when the
/// client's `ClientHello` carries `early_data` (§4.2.10), counted as the
/// records' protected fragments. The server never issues a ticket, so no
/// `max_early_data_size` of its own exists; 2^14 is the size of one full
/// record, as BoringSSL takes.
pub(super) const MAX_EARLY_DATA_SKIPPED: usize = 1 << 14;

/// How many dummy `change_cipher_spec` records the server drops during
/// the handshake; the next is an `unexpected_message`. A resource bound,
/// not an RFC 8446 rule (§5 only says to drop them): a client sends one,
/// so this stops a peer from keeping the handshake open on records that
/// cost it nothing. BoringSSL takes the same number.
pub(super) const MAX_CCS_RECEIVED: u8 = 32;

/// Everything beside the state: the configuration and the generator,
/// the send buffer, the record keys of both directions, and what was
/// settled or is still to be sent.
pub(super) struct Link<'c, 'b> {
    pub(super) config: ServerConfig<'c>,
    pub(super) drbg: Drbg,
    pub(super) send: SendBuf<'b>,
    pub(super) rx: Option<RecordCipher>,
    pub(super) tx: Option<RecordCipher>,
    /// While the client may still be sending the 0-RTT records the server
    /// skips (§4.2.10): how many more bytes it skips.
    pub(super) skip_early: Option<usize>,
    pub(super) cpu: CpuFeatures,
    /// The dummy `change_cipher_spec` of the middlebox compatibility mode
    /// went out (§D.4).
    pub(super) ccs_sent: bool,
    /// How many dummy `change_cipher_spec` records came in, at most
    /// [`MAX_CCS_RECEIVED`].
    pub(super) ccs_received: u8,
    pub(super) suite: Option<CipherSuite>,
    pub(super) group: Option<NamedGroup>,
    pub(super) hello_retried: bool,
    /// The index of the credential the server authenticated with.
    pub(super) credential: Option<usize>,
    pub(super) signature_scheme: Option<SignatureScheme>,
    pub(super) alpn: Option<&'c [u8]>,
    pub(super) server_name: [u8; MAX_NAME_LEN],
    pub(super) server_name_len: usize,
    /// Where the first code points of the client's `signature_algorithms`
    /// are kept, as the caller provided it; empty when it provided none.
    pub(super) peer_sigalgs: &'b mut [u16],
    pub(super) peer_sigalgs_len: usize,
    /// The client's `record_size_limit` (RFC 8449), when it sent one.
    pub(super) peer_record_size_limit: Option<u16>,
    /// The cap the caller set on the content of the server's records.
    pub(super) max_send: u16,
    /// The longest content of a record the server protects: the cap, and
    /// the client's `record_size_limit` once the server answered it.
    pub(super) max_content: usize,
    /// The server's `KeyUpdate` waiting for room, and whether it asked
    /// the client for one.
    pub(super) key_update: KeyUpdates,
    pub(super) peer_closed: bool,
    pub(super) closing: Closing,
    /// The alert for the error that failed the connection, not sent yet.
    pub(super) alert_due: Option<AlertDescription>,
    /// The room [`write_plain`](super::Connection::write_plain) offered.
    pub(super) offer: Option<usize>,
}

impl<'c, 'b> Link<'c, 'b> {
    pub(super) fn new(
        config: ServerConfig<'c>,
        drbg: Drbg,
        send: SendBuf<'b>,
        cpu: CpuFeatures,
    ) -> Self {
        Link {
            config,
            drbg,
            send,
            rx: None,
            tx: None,
            skip_early: None,
            cpu,
            ccs_sent: false,
            ccs_received: 0,
            suite: None,
            group: None,
            hello_retried: false,
            credential: None,
            signature_scheme: None,
            alpn: None,
            server_name: [0; MAX_NAME_LEN],
            server_name_len: 0,
            peer_sigalgs: &mut [],
            peer_sigalgs_len: 0,
            peer_record_size_limit: None,
            max_send: DEFAULT_SEND_FRAGMENT,
            max_content: MAX_PLAINTEXT_LEN,
            key_update: KeyUpdates::new(),
            peer_closed: false,
            closing: Closing::Open,
            alert_due: None,
            offer: None,
        }
    }

    /// Keeps the client's `record_size_limit` and, as many as the
    /// caller's store holds, the first code points of its
    /// `signature_algorithms`, for the accessors.
    pub(super) fn keep_client_lists(&mut self, hello: &ClientHello<'_>) {
        self.peer_record_size_limit = hello.record_size_limit();
        self.peer_sigalgs_len = hello.copy_signature_algorithms(self.peer_sigalgs);
    }
}
