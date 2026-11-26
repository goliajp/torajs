//! [`Flight12`], the client's TLS 1.2 handshake after the `ServerHello`
//! (RFC 5246 §7.3):
//! ```text
//! Certificate → ServerKeyExchange → [CertificateRequest] → ServerHelloDone
//! → (the client's answer) → ChangeCipherSpec → Finished
//! ```

mod answer;

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::p384;

use super::certificate::{self, CertCheck};
use super::key_exchange::{self, KxCheck, SERVER_KEY_EXCHANGE};
use super::secrets::{KeyBlock, VERIFY_DATA_LEN, check_finished};
use super::server_hello::ServerHello12;
use crate::cipher_suite::CipherSuite;
use crate::client::certificate::Authority;
use crate::client::flight::FINISHED;
use crate::client::key_share::{KeyShares, SharedSecret};
use crate::client::{ClientConfig, ClientHello, RANDOM_LEN, ServerCertVerifier};
use crate::conn::certificate::{CERTIFICATE, PeerKey};
use crate::conn::message_body;
use crate::error::Error;
use crate::key_schedule::{HashAlgorithm, Transcript};
use crate::record::tls12::Tls12Cipher;
use crate::registry::{NamedGroup, SignatureScheme};

/// `hello_request` (RFC 5246 §7.4).
pub(crate) const HELLO_REQUEST: u8 = 0;
/// `server_hello_done` (RFC 5246 §7.4).
pub(crate) const SERVER_HELLO_DONE: u8 = 14;

/// How many `HelloRequest`s the handshake ignores, the bound TLS 1.3 sets
/// on dummy `change_cipher_spec` records; the next is unexpected.
const MAX_HELLO_REQUESTS: u8 = 32;

/// Where the TLS 1.2 handshake stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step12 {
    Certificate,
    ServerKeyExchange,
    RequestOrDone,
    /// The `ServerHelloDone` came; the client's answer is due.
    Answer,
    /// The client's `Finished` is out; the server's `ChangeCipherSpec` is
    /// expected.
    Ccs,
    Finished,
    Complete,
}

/// What a message of the server's flight led to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Progress12 {
    More,
    /// The `ServerHelloDone` came: [`Flight12::answer`] writes the
    /// client's flight.
    Answer,
    /// The server's `Finished` checked out.
    Complete,
}

/// The premaster secret and the client's public key, for the
/// `ClientKeyExchange`.
struct Exchange {
    shared: SharedSecret,
    public: [u8; p384::UNCOMPRESSED_LEN],
    public_len: usize,
}

/// The key block, until the server's `ChangeCipherSpec`, and the
/// `verify_data` the server must send; both wiped on drop.
struct Pending12 {
    block: Option<KeyBlock>,
    server_verify: [u8; VERIFY_DATA_LEN],
}

impl Drop for Pending12 {
    fn drop(&mut self) {
        zeroize(&mut self.server_verify);
    }
}

/// The client's TLS 1.2 handshake after the `ServerHello`, under the hash
/// `H` of the suite's PRF. The `ClientHello`'s private keys are wiped once
/// the shared secret is computed, the premaster and master secrets once
/// the client's flight is written.
pub(crate) struct Flight12<'c, H: HashAlgorithm, V> {
    config: ClientConfig<'c>,
    client_random: [u8; RANDOM_LEN],
    /// The `ClientHello`'s private keys, until the `ServerKeyExchange`.
    shares: Option<KeyShares>,
    authority: Authority<'c, V>,
    suite: CipherSuite,
    transcript: Transcript<H>,
    server_random: [u8; RANDOM_LEN],
    cpu: CpuFeatures,
    peer_key: Option<PeerKey>,
    exchange: Option<Exchange>,
    group: Option<NamedGroup>,
    scheme: Option<SignatureScheme>,
    certificate_requested: bool,
    pending: Option<Pending12>,
    hello_requests: u8,
    step: Step12,
}

impl<'c, H: HashAlgorithm, V: ServerCertVerifier> Flight12<'c, H, V> {
    /// The handshake after `server_hello`; `transcript` covers both hellos.
    pub(crate) fn new(
        hello: ClientHello<'c>,
        server_hello: &ServerHello12<'_, '_>,
        transcript: Transcript<H>,
        authority: Authority<'c, V>,
        cpu: CpuFeatures,
    ) -> Self {
        // the rest of the ClientHello, its first key share with it, is
        // dropped here
        Flight12 {
            config: *hello.config(),
            client_random: *hello.random(),
            shares: Some(hello.shares),
            authority,
            suite: server_hello.suite,
            transcript,
            server_random: *server_hello.random,
            cpu,
            peer_key: None,
            exchange: None,
            group: None,
            scheme: None,
            certificate_requested: false,
            pending: None,
            hello_requests: 0,
            step: Step12::Certificate,
        }
    }

    pub(crate) const fn suite(&self) -> CipherSuite {
        self.suite
    }

    /// The curve of the `ServerKeyExchange`.
    pub(crate) const fn group(&self) -> Option<NamedGroup> {
        self.group
    }

    /// The scheme of the `ServerKeyExchange` signature.
    pub(crate) const fn scheme(&self) -> Option<SignatureScheme> {
        self.scheme
    }

    /// Whether a message of `msg_type` may come now (RFC 5246 §7.3): a
    /// `HelloRequest` until the server's `ChangeCipherSpec`, after which
    /// only its `Finished` (§7.4.9).
    pub(crate) fn takes(&self, msg_type: u8) -> bool {
        if msg_type == HELLO_REQUEST {
            return !matches!(self.step, Step12::Finished | Step12::Complete);
        }
        match self.step {
            Step12::Certificate => msg_type == CERTIFICATE,
            Step12::ServerKeyExchange => msg_type == SERVER_KEY_EXCHANGE,
            Step12::RequestOrDone => {
                msg_type == SERVER_HELLO_DONE
                    || (msg_type == certificate::CERTIFICATE_REQUEST && !self.certificate_requested)
            }
            Step12::Finished => msg_type == FINISHED,
            Step12::Answer | Step12::Ccs | Step12::Complete => false,
        }
    }

    /// Whether a message of `msg_type` must end its record: the client
    /// answers a `ServerHelloDone`, and protection changes after the
    /// server's `Finished`. Messages before them may share records (RFC
    /// 5246 §6.2.1).
    pub(crate) const fn ends_record(msg_type: u8) -> bool {
        msg_type == SERVER_HELLO_DONE || msg_type == FINISHED
    }

    /// Reads one message of the server's flight (header included).
    pub(crate) fn read(&mut self, message: &[u8]) -> Result<Progress12, Error> {
        let msg_type = *message.first().ok_or(Error::DecodeError)?;
        if !self.takes(msg_type) {
            return Err(Error::UnexpectedMessage);
        }
        if msg_type == HELLO_REQUEST {
            return self.hello_request(message);
        }
        let next = match self.step {
            Step12::Certificate => self.certificate(message)?,
            Step12::ServerKeyExchange => self.key_exchange(message)?,
            Step12::RequestOrDone if msg_type == certificate::CERTIFICATE_REQUEST => {
                certificate::read_request(message)?;
                self.certificate_requested = true;
                Step12::RequestOrDone
            }
            Step12::RequestOrDone => self.hello_done(message)?,
            Step12::Finished => self.finished(message)?,
            _ => return Err(Error::UnexpectedMessage),
        };
        if next != Step12::Complete {
            self.transcript.update(message);
        }
        self.step = next;
        Ok(match next {
            Step12::Answer => Progress12::Answer,
            Step12::Complete => Progress12::Complete,
            _ => Progress12::More,
        })
    }

    /// A `HelloRequest` during the handshake is ignored and left out of
    /// the transcript (RFC 5246 §7.4.1.1); its body must be empty.
    fn hello_request(&mut self, message: &[u8]) -> Result<Progress12, Error> {
        if !message_body(message, HELLO_REQUEST)?.is_empty() {
            return Err(Error::DecodeError);
        }
        if self.hello_requests == MAX_HELLO_REQUESTS {
            return Err(Error::UnexpectedMessage);
        }
        self.hello_requests = self.hello_requests.saturating_add(1);
        Ok(Progress12::More)
    }

    fn certificate(&mut self, message: &[u8]) -> Result<Step12, Error> {
        let config = &self.config;
        let check = CertCheck {
            min_rsa_bits: config.min_rsa_bits(),
            groups: config.groups(),
            suite: self.suite,
        };
        self.peer_key = Some(certificate::read(message, &check, &self.authority)?);
        Ok(Step12::ServerKeyExchange)
    }

    /// Verifies the signature, then computes the shared secret and drops,
    /// and so wipes, the client's private keys.
    fn key_exchange(&mut self, message: &[u8]) -> Result<Step12, Error> {
        let key = self.peer_key.take().ok_or(Error::UnexpectedMessage)?;
        let check = KxCheck {
            groups: self.config.groups(),
            schemes: self.config.signature_schemes(),
            client_random: &self.client_random,
            server_random: &self.server_random,
        };
        let params = key_exchange::read(message, &check, &key)?;
        let shares = self.shares.take().ok_or(Error::UnexpectedMessage)?;
        let share = shares.share(params.group);
        let shared = shares.agree(&share, params.public)?;
        let mut public = [0; p384::UNCOMPRESSED_LEN];
        let public_len = share.public().len();
        public
            .get_mut(..public_len)
            .ok_or(Error::IllegalParameter)?
            .copy_from_slice(share.public());
        self.exchange = Some(Exchange {
            shared,
            public,
            public_len,
        });
        self.group = Some(params.group);
        self.scheme = Some(params.scheme);
        Ok(Step12::RequestOrDone)
    }

    fn hello_done(&mut self, message: &[u8]) -> Result<Step12, Error> {
        if !message_body(message, SERVER_HELLO_DONE)?.is_empty() {
            return Err(Error::DecodeError);
        }
        if self.exchange.is_none() {
            return Err(Error::UnexpectedMessage);
        }
        Ok(Step12::Answer)
    }

    fn finished(&mut self, message: &[u8]) -> Result<Step12, Error> {
        let pending = self.pending.as_ref().ok_or(Error::UnexpectedMessage)?;
        check_finished(&pending.server_verify, message_body(message, FINISHED)?)?;
        self.pending = None;
        Ok(Step12::Complete)
    }

    /// The server's `ChangeCipherSpec`: accepted only after the client's
    /// `Finished`, when the keys exist; gives the server's record
    /// protection.
    pub(crate) fn change_cipher_spec(&mut self) -> Result<Tls12Cipher, Error> {
        if self.step != Step12::Ccs {
            return Err(Error::UnexpectedMessage);
        }
        let block = self
            .pending
            .as_mut()
            .and_then(|p| p.block.take())
            .ok_or(Error::UnexpectedMessage)?;
        let aead = self.suite.aead();
        let rx = Tls12Cipher::new(aead, block.server_key(), block.server_iv(), self.cpu)?;
        self.step = Step12::Finished;
        Ok(rx)
    }
}

#[cfg(test)]
mod tests;
