//! The client's answer to the server's `ServerHelloDone` (RFC 5246 §7.3):
//! an empty `Certificate` when asked for one, the `ClientKeyExchange`,
//! `ChangeCipherSpec` and the client's `Finished`.

use torajs_crypto::aead::TAG_LEN;
use torajs_crypto::ct::zeroize::zeroize;

use super::{Flight12, Pending12, Step12};
use crate::client::ServerCertVerifier;
use crate::client::flight::FINISHED;
use crate::conn::{CCS_RECORD, Protect};
use crate::error::Error;
use crate::key_schedule::HashAlgorithm;
use crate::record::tls12::Tls12Cipher;
use crate::record::{AeadAlgorithm, ContentType, HEADER_LEN, RecordHeader};
use crate::tls12::certificate::EMPTY_CERTIFICATE;
use crate::tls12::secrets::{MasterSecret, VERIFY_DATA_LEN};

/// `client_key_exchange` (RFC 5246 §7.4).
const CLIENT_KEY_EXCHANGE: u8 = 16;

/// The client's `Finished`: header and `verify_data`.
const FINISHED_LEN: usize = 4 + VERIFY_DATA_LEN;

/// The header of a `Finished` whose `verify_data` is 12 bytes long.
const FINISHED_HEADER: [u8; 4] = [FINISHED, 0, 0, 12];

const _: () = assert!(VERIFY_DATA_LEN == 12);

impl<H: HashAlgorithm, V: ServerCertVerifier> Flight12<'_, H, V> {
    /// Writes the client's flight at the start of `out` and returns its
    /// length and the client's record protection, under which the
    /// `Finished` is already sealed.
    ///
    /// The unprotected handshake record carries the empty `Certificate`
    /// when the server asked for one and the `ClientKeyExchange`; then
    /// come the extended master secret (RFC 7627 §4) over the transcript
    /// up to that message, the key block, `ChangeCipherSpec` and the
    /// `Finished`. The key block and the expected server `verify_data`
    /// are kept, and the premaster and master secrets wiped.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] when the whole flight does not fit in
    /// `out`, which is then left as it was; [`Error::UnexpectedMessage`]
    /// before the `ServerHelloDone`.
    pub(crate) fn answer(&mut self, out: &mut [u8]) -> Result<(usize, Tls12Cipher), Error> {
        if self.step != Step12::Answer {
            return Err(Error::UnexpectedMessage);
        }
        let exchange = self.exchange.as_ref().ok_or(Error::UnexpectedMessage)?;
        // a public key is at most an uncompressed P-384 point, 97 bytes, so
        // every length added up here stays below 400
        let messages_len = self.certificate_len() + 4 + 1 + exchange.public_len;
        let explicit = match self.suite.aead() {
            AeadAlgorithm::ChaCha20Poly1305 => 0,
            AeadAlgorithm::Aes128Gcm | AeadAlgorithm::Aes256Gcm => 8,
        };
        let finished_record = HEADER_LEN + explicit + FINISHED_LEN + TAG_LEN;
        let total = HEADER_LEN + messages_len + CCS_RECORD.len() + finished_record;
        let out = out.get_mut(..total).ok_or(Error::BufferTooSmall)?;
        let (messages, rest) = out.split_at_mut(HEADER_LEN + messages_len);
        self.write_messages(messages)?;
        let (mut tx, master) = self.derive_keys()?;
        let (ccs, record) = rest.split_at_mut(CCS_RECORD.len());
        ccs.copy_from_slice(&CCS_RECORD);
        let sealed = self.write_finished(&mut tx, &master, record)?;
        self.exchange = None;
        self.step = Step12::Ccs;
        Ok((total - finished_record + sealed, tx))
    }

    const fn certificate_len(&self) -> usize {
        if self.certificate_requested {
            EMPTY_CERTIFICATE.len()
        } else {
            0
        }
    }

    /// The unprotected handshake record of the empty `Certificate`, when
    /// asked for, and the `ClientKeyExchange`, both taken into the
    /// transcript; `out` is exactly as long as the record.
    fn write_messages(&mut self, out: &mut [u8]) -> Result<(), Error> {
        let exchange = self.exchange.as_ref().ok_or(Error::UnexpectedMessage)?;
        let public = exchange
            .public
            .get(..exchange.public_len)
            .ok_or(Error::BufferTooSmall)?;
        let key_len = u8::try_from(public.len()).map_err(|_| Error::MessageTooLong)?;
        let (head, messages) = out
            .split_first_chunk_mut::<HEADER_LEN>()
            .ok_or(Error::BufferTooSmall)?;
        *head = RecordHeader::new(ContentType::Handshake, messages.len())?.encode();
        let (certificate, key_exchange) = messages.split_at_mut(self.certificate_len());
        if self.certificate_requested {
            certificate.copy_from_slice(&EMPTY_CERTIFICATE);
            self.transcript.update(certificate);
        }
        let [t, l0, l1, l2, n, key @ ..] = key_exchange else {
            return Err(Error::BufferTooSmall);
        };
        let [_, a, b, c] = (u32::from(key_len) + 1).to_be_bytes();
        (*t, *l0, *l1, *l2, *n) = (CLIENT_KEY_EXCHANGE, a, b, c, key_len);
        key.copy_from_slice(public);
        self.transcript.update(key_exchange);
        Ok(())
    }

    /// The extended master secret over the transcript so far, the key
    /// block, which is kept for the server's protection, and the client's
    /// protection; the premaster secret is wiped here, the master secret
    /// when [`answer`](Self::answer) drops it.
    fn derive_keys(&mut self) -> Result<(Tls12Cipher, MasterSecret), Error> {
        let exchange = self.exchange.take().ok_or(Error::UnexpectedMessage)?;
        let hash = self.transcript.hash();
        let master = MasterSecret::extended::<H>(exchange.shared.as_bytes(), hash.as_ref());
        let aead = self.suite.aead();
        let block = master.key_block::<H>(aead, &self.server_random, &self.client_random);
        let tx = Tls12Cipher::new(aead, block.client_key(), block.client_iv(), self.cpu)?;
        self.pending = Some(Pending12 {
            block: Some(block),
            server_verify: [0; VERIFY_DATA_LEN],
        });
        Ok((tx, master))
    }

    /// Seals the client's `Finished` under `tx` into `record`, then derives
    /// the `verify_data` the server must send; returns the record length.
    fn write_finished(
        &mut self,
        tx: &mut Tls12Cipher,
        master: &MasterSecret,
        record: &mut [u8],
    ) -> Result<usize, Error> {
        let mut client_verify = master.verify_data::<H>(true, self.transcript.hash().as_ref());
        let offset = tx.content_offset();
        let finished = record
            .get_mut(offset..)
            .and_then(|r| r.first_chunk_mut::<FINISHED_LEN>())
            .ok_or(Error::BufferTooSmall)?;
        let (header, verify_data) = finished.split_at_mut(4);
        header.copy_from_slice(&FINISHED_HEADER);
        verify_data.copy_from_slice(&client_verify);
        zeroize(&mut client_verify);
        self.transcript.update(finished);
        let sealed = tx.seal(ContentType::Handshake, record, FINISHED_LEN)?;
        let pending = self.pending.as_mut().ok_or(Error::UnexpectedMessage)?;
        pending.server_verify = master.verify_data::<H>(false, self.transcript.hash().as_ref());
        Ok(sealed)
    }
}
