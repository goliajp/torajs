// a client written by hand against a server that asks for its
// certificate: this crate's ClientHello and ServerFlight read the
// server's side, the key schedule gives the client's keys, and the
// client's Certificate, CertificateVerify and Finished are built here so
// that a test can change them; a test crate takes it with
// `#[path = "common/client_auth.rs"] mod client_auth;` after `mod conn;`,
// `mod server;` and `mod stepped;`
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::sync::LazyLock;

use torajs_crypto::Digest;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_crypto::sha2::{Sha256, Sha384};
use torajs_crypto::{p256, rsa};
use torajs_tls::client::{
    ClientConfig, ClientHello, Progress, ServerCheck, ServerFlight, ServerHelloMessage,
};
use torajs_tls::codec::split_handshake_message;
use torajs_tls::key_schedule::{EarlySecret, FinishedKey, HashAlgorithm, Suite, Transcript};
use torajs_tls::record::{ContentType, RecordCipher};
use torajs_tls::server::{ClientAuth, ClientCertVerifier, ClientCheck, Connection, ServerConfig};
use torajs_tls::{Error, Rejection, SignatureScheme};
use torajs_x509::pkcs8::{OneAsymmetricKey, PrivateKey};
use torajs_x509::{Cert, TrustAnchor, UnixTime, Verifier};

use super::conn::{open_all, plain_record, seal};
use super::server::{ANCHORS, CPU, Counter, NOW};
use super::stepped::{CCS, HS, split_flight};

pub const CA: &[u8] = include_bytes!("../data/client/ca.crt.der");
pub const INT: &[u8] = include_bytes!("../data/client/int.crt.der");
pub const P256_CERT: &[u8] = include_bytes!("../data/client/p256.crt.der");
pub const P256_KEY: &[u8] = include_bytes!("../data/client/p256.key.der");
pub const RSA_CERT: &[u8] = include_bytes!("../data/client/rsa2048.crt.der");
pub const RSA_KEY: &[u8] = include_bytes!("../data/client/rsa2048.key.der");
pub const SERVER_EKU: &[u8] = include_bytes!("../data/client/server-eku.crt.der");
pub const P521_CERT: &[u8] = include_bytes!("../data/client/p521.crt.der");
pub const RSA1024_CERT: &[u8] = include_bytes!("../data/client/rsa1024.crt.der");
pub const RSA8192_CERT: &[u8] = include_bytes!("../data/client/rsa8192.crt.der");
pub const PSS_CERT: &[u8] = include_bytes!("../data/client/pss.crt.der");
pub const KEY_ENCIPHERMENT: &[u8] = include_bytes!("../data/client/keyenc.crt.der");
pub const VIA_INT: &[u8] = include_bytes!("../data/client/via-int.crt.der");

/// The client root, as the server trusts it.
pub static CLIENT_ANCHORS: LazyLock<[TrustAnchor<'static>; 1]> =
    LazyLock::new(|| [TrustAnchor::from_cert_der(CA).unwrap()]);

/// What the tests' verifier saw: how often it was called, and the
/// intermediates of its last call.
#[derive(Default)]
pub struct Seen {
    pub calls: Cell<usize>,
    pub intermediates: RefCell<Vec<Vec<u8>>>,
}

/// Path building to the client root, recording each call; or, with
/// `refuse`, a refusal of every chain.
pub struct Counting {
    pub anchors: &'static [TrustAnchor<'static>],
    pub refuse: Option<Rejection>,
    pub seen: Seen,
}

impl Counting {
    pub fn new() -> Self {
        Counting {
            anchors: &CLIENT_ANCHORS[..],
            refuse: None,
            seen: Seen::default(),
        }
    }
}

impl ClientCertVerifier for Counting {
    fn verify_client_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        now: UnixTime,
    ) -> Result<(), Rejection> {
        self.seen.calls.set(self.seen.calls.get() + 1);
        *self.seen.intermediates.borrow_mut() = intermediates.iter().map(|c| c.to_vec()).collect();
        if let Some(refusal) = self.refuse {
            return Err(refusal);
        }
        Verifier::new(self.anchors).verify_client_cert(end_entity, intermediates, now)?;
        Ok(())
    }
}

pub type Check<'v> = ClientCheck<'static, &'v Counting>;
pub type Authed<'b, 'v> = Connection<'static, 'b, Check<'v>>;

pub fn required(v: &Counting) -> Check<'_> {
    ClientCheck::required(v, NOW)
}

pub fn optional(v: &Counting) -> Check<'_> {
    ClientCheck::optional(v, NOW)
}

pub fn authed<'b, 'v>(
    config: ServerConfig<'static>,
    check: Check<'v>,
    r: &'b mut [u8],
    s: &'b mut [u8],
) -> Authed<'b, 'v> {
    Connection::with_client_check(config, check, &mut Counter(2), CPU, r, s).unwrap()
}

/// Hands `bytes` to the server, as many as its receive buffer takes at a
/// time; stops at the first error.
pub fn feed<A: ClientAuth>(s: &mut Connection<'_, '_, A>, mut bytes: &[u8]) -> Result<(), Error> {
    while !bytes.is_empty() {
        let n = s.recv_buf().len().min(bytes.len());
        assert!(n > 0, "the receive buffer is full");
        s.recv_buf()[..n].copy_from_slice(&bytes[..n]);
        s.recv_ack(n)?;
        bytes = &bytes[n..];
    }
    Ok(())
}

/// Takes everything the server has to send.
pub fn drain<A: ClientAuth>(s: &mut Connection<'_, '_, A>) -> Vec<u8> {
    let out = s.send_buf().to_vec();
    s.send_ack(out.len()).unwrap();
    out
}

/// A long-period generator for the randomness of a client's
/// signature: RSA signing reports an entropy error with a `Counter`,
/// whose bytes cycle within 256 values.
pub struct Xorshift(pub u64);

impl EntropySource for Xorshift {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        for b in buf {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            *b = (self.0 >> 24) as u8;
        }
        Ok(())
    }
}

/// A client's private key, signing its `CertificateVerify`.
pub enum ClientKey {
    P256(p256::SecretKey),
    Rsa(Box<rsa::PrivateKey>),
}

impl ClientKey {
    pub fn from_pkcs8(der: &[u8]) -> Self {
        match OneAsymmetricKey::from_der(der).unwrap().private_key() {
            PrivateKey::P256(k) => {
                ClientKey::P256(p256::SecretKey::from_bytes(k.scalar()).unwrap())
            }
            PrivateKey::Rsa(k) => ClientKey::Rsa(Box::new(
                rsa::PrivateKey::new(
                    k.modulus(),
                    k.public_exponent(),
                    k.prime1(),
                    k.prime2(),
                    k.exponent1(),
                    k.exponent2(),
                    k.coefficient(),
                )
                .unwrap(),
            )),
            _ => panic!("a key the tests do not sign with"),
        }
    }

    pub fn p256() -> Self {
        ClientKey::from_pkcs8(P256_KEY)
    }

    pub fn rsa() -> Self {
        ClientKey::from_pkcs8(RSA_KEY)
    }

    /// The scheme the tests sign with.
    pub fn scheme(&self) -> SignatureScheme {
        match self {
            ClientKey::P256(_) => SignatureScheme::EcdsaSecp256r1Sha256,
            ClientKey::Rsa(_) => SignatureScheme::RsaPssRsaeSha256,
        }
    }

    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        let digest = Sha256::digest(message);
        match self {
            ClientKey::P256(k) => {
                let sig = k.sign(digest.as_ref(), &mut Xorshift(5)).unwrap();
                sig.to_der(&mut [0; p256::MAX_DER_LEN]).to_vec()
            }
            ClientKey::Rsa(k) => {
                let mut out = vec![0u8; k.modulus_len()];
                let n = k
                    .sign_pss::<Sha256>(&digest, 32, &mut Xorshift(5), &mut out)
                    .unwrap();
                out.truncate(n);
                out
            }
        }
    }
}

/// A handshake message of `msg_type` around `body`.
pub fn message(msg_type: u8, body: &[u8]) -> Vec<u8> {
    let mut m = vec![msg_type];
    m.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    m.extend_from_slice(body);
    m
}

/// A `Certificate` with `context` and `(cert_data, extensions)` entries.
pub fn certificate(context: &[u8], entries: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut list = Vec::new();
    for (cert, exts) in entries {
        list.extend_from_slice(&(cert.len() as u32).to_be_bytes()[1..]);
        list.extend_from_slice(cert);
        list.extend_from_slice(&(exts.len() as u16).to_be_bytes());
        list.extend_from_slice(exts);
    }
    let mut body = vec![context.len() as u8];
    body.extend_from_slice(context);
    body.extend_from_slice(&(list.len() as u32).to_be_bytes()[1..]);
    body.extend_from_slice(&list);
    message(11, &body)
}

/// A `Certificate` of one chain, end entity first.
pub fn chain(certs: &[&[u8]]) -> Vec<u8> {
    let entries: Vec<(&[u8], &[u8])> = certs.iter().map(|c| (*c, &b""[..])).collect();
    certificate(b"", &entries)
}

/// A `CertificateVerify` with `code` and `signature`.
pub fn certificate_verify(code: u16, signature: &[u8]) -> Vec<u8> {
    let mut body = code.to_be_bytes().to_vec();
    body.extend_from_slice(&(signature.len() as u16).to_be_bytes());
    body.extend_from_slice(signature);
    message(15, &body)
}

pub const CLIENT_CONTEXT: &[u8; 33] = b"TLS 1.3, client CertificateVerify";
pub const SERVER_CONTEXT: &[u8; 33] = b"TLS 1.3, server CertificateVerify";

/// The client's side of one handshake, from its `ClientHello` to the
/// server's flight, with what it needs for its second flight.
pub struct Hand<H: HashAlgorithm> {
    /// The transcript up to the last message added.
    pub transcript: Transcript<H>,
    /// The client's handshake traffic key.
    pub tx: RecordCipher,
    /// The server's application traffic key, which its alerts come under.
    pub rx: RecordCipher,
    /// The client's application traffic key.
    pub app_tx: RecordCipher,
    /// The client's handshake and application traffic secrets.
    pub secrets: (Vec<u8>, Vec<u8>),
    pub finished_key: FinishedKey<H>,
    /// The server's flight, message by message.
    pub server_messages: Vec<Vec<u8>>,
}

impl<H: HashAlgorithm> Hand<H> {
    /// Sends `sent`, the `ClientHello` of `hello` as it goes out, and reads
    /// the server's answer, following a `HelloRetryRequest`.
    pub fn start<A: ClientAuth>(
        s: &mut Connection<'_, '_, A>,
        mut hello: ClientHello<'static>,
        sent: &[u8],
    ) -> Self {
        feed(s, &plain_record(HS, sent)).unwrap();
        let mut out = drain(s);
        let (first, _) = split_flight(&out);
        let mut transcript = Transcript::<H>::new();
        transcript.update(sent);
        if let ServerHelloMessage::HelloRetryRequest(hrr) =
            ServerHelloMessage::parse(&first).unwrap()
        {
            let mut second = vec![0; 2048];
            let len = hello.retry(&hrr, &mut second).unwrap();
            second.truncate(len);
            transcript = Transcript::<H>::after_retry(sent);
            transcript.update(&first);
            transcript.update(&second);
            let mut record = CCS.to_vec();
            record.extend(plain_record(HS, &second));
            feed(s, &record).unwrap();
            out = drain(s);
        }
        Hand::read_flight(&hello, transcript, &out).expect("the server's whole flight")
    }

    /// Reads `out`, the server's answer to `hello` in whole records, after
    /// `transcript`; `None` while `out` does not yet hold the server's
    /// `Finished`.
    pub fn read_flight(
        hello: &ClientHello<'static>,
        mut transcript: Transcript<H>,
        out: &[u8],
    ) -> Option<Self> {
        let (server_hello, protected) = split_flight(out);
        let ServerHelloMessage::ServerHello(sh) = ServerHelloMessage::parse(&server_hello).unwrap()
        else {
            panic!("not a ServerHello");
        };
        transcript.update(&server_hello);
        let suite = Suite::<H>::try_from(sh.cipher_suite()).unwrap();
        // this crate's client checks the server's CertificateVerify and
        // Finished over the transcript the CertificateRequest is part of
        let check = ServerCheck::new(Verifier::new(&ANCHORS[..]), NOW);
        let mut flight = ServerFlight::new(hello, &sh, transcript.clone(), check).unwrap();

        let shared = hello.agree(&sh).unwrap();
        let hs = EarlySecret::<H>::new().into_handshake_secret(shared.as_bytes());
        let hello_hash = transcript.hash();
        let client_hs = hs.client_handshake_traffic_secret(&hello_hash);
        let server_hs = hs.server_handshake_traffic_secret(&hello_hash);
        let mut server_rx = server_hs.traffic_key(suite).record_cipher(CPU);
        let mut bytes = Vec::new();
        for (ty, content) in open_all(&mut server_rx, &protected) {
            assert_eq!(ty, ContentType::Handshake);
            bytes.extend(content);
        }
        let mut rest = &bytes[..];
        let mut server_messages = Vec::new();
        let mut progress = Progress::More;
        while let Some((m, after)) = split_handshake_message(rest) {
            progress = flight.read(m).unwrap();
            transcript.update(m);
            server_messages.push(m.to_vec());
            rest = after;
        }
        if !rest.is_empty() || progress != Progress::Complete {
            return None;
        }
        let master = hs.into_master_secret();
        let server_app = master.server_application_traffic_secret(&transcript.hash());
        let client_app = master.client_application_traffic_secret(&transcript.hash());
        Some(Hand {
            app_tx: client_app.traffic_key(suite).record_cipher(CPU),
            secrets: (
                client_hs.as_bytes().to_vec(),
                client_app.as_bytes().to_vec(),
            ),
            transcript,
            tx: client_hs.traffic_key(suite).record_cipher(CPU),
            rx: server_app.traffic_key(suite).record_cipher(CPU),
            finished_key: client_hs.finished_key(),
            server_messages,
        })
    }

    /// Adds `message` to the transcript and returns it.
    pub fn add(&mut self, message: Vec<u8>) -> Vec<u8> {
        self.transcript.update(&message);
        message
    }

    /// A `CertificateVerify` of `key` over the transcript so far, with
    /// `context`, under the key's scheme.
    pub fn certificate_verify(&self, key: &ClientKey, context: &[u8; 33]) -> Vec<u8> {
        let mut signed = vec![b' '; 64];
        signed.extend_from_slice(context);
        signed.push(0);
        signed.extend_from_slice(self.transcript.hash().as_ref());
        certificate_verify(key.scheme().code(), &key.sign(&signed))
    }

    /// The client's `Finished` over the transcript so far.
    pub fn finished(&self) -> Vec<u8> {
        let verify_data = self.finished_key.verify_data(&self.transcript.hash());
        message(20, verify_data.as_ref())
    }

    /// `content` as one protected handshake record.
    pub fn record(&mut self, content: &[u8]) -> Vec<u8> {
        seal(&mut self.tx, ContentType::Handshake, content)
    }

    /// The whole second flight of a client with `certs` and `key`, or an
    /// empty `Certificate`, in one record.
    pub fn second_flight(&mut self, certs: &[&[u8]], key: Option<&ClientKey>) -> Vec<u8> {
        let mut content = self.add(chain(certs));
        if let Some(key) = key {
            let cv = self.certificate_verify(key, CLIENT_CONTEXT);
            content.extend(self.add(cv));
        }
        content.extend(self.finished());
        self.record(&content)
    }

    /// The records the server sent under its application traffic key.
    pub fn open(&mut self, out: &[u8]) -> Vec<(ContentType, Vec<u8>)> {
        open_all(&mut self.rx, out)
    }
}

/// A `ClientHello` of `config` and its bytes.
pub fn client_hello(config: ClientConfig<'static>) -> (ClientHello<'static>, Vec<u8>) {
    let hello = ClientHello::new(config, &mut Counter(1)).unwrap();
    let mut out = vec![0; 2048];
    let len = hello.encode(&mut out).unwrap();
    out.truncate(len);
    (hello, out)
}

pub type Hand256 = Hand<Sha256>;
pub type Hand384 = Hand<Sha384>;
