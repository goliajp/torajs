// a server Connection against this crate's client, in memory; a test
// crate takes it with `#[path = "common/server.rs"] mod server;`
#![allow(dead_code)]

use std::sync::LazyLock;

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::client::{self, ClientConfig, ClientHello, DnsName, ServerCheck};
use torajs_tls::server::{self, Credential, RECOMMENDED_BUFFER_LEN, ServerConfig, SigningKey};
use torajs_tls::{Error, MIN_BUFFER_LEN, SignatureScheme};
use torajs_x509::{TrustAnchor, UnixTime, Verifier};

pub const CPU: CpuFeatures = CpuFeatures::compile_time();
pub const NOW: UnixTime = UnixTime::from_secs(1_800_000_000);

pub const CA: &[u8] = include_bytes!("../data/server/ca.crt.der");
pub const P256_CERT: &[u8] = include_bytes!("../data/server/p256.crt.der");
pub const P256_KEY: &[u8] = include_bytes!("../data/server/p256.key.der");
pub const P384_CERT: &[u8] = include_bytes!("../data/server/p384.crt.der");
pub const P384_KEY: &[u8] = include_bytes!("../data/server/p384.key.der");
pub const RSA_CERT: &[u8] = include_bytes!("../data/server/rsa2048.crt.der");
pub const RSA_KEY: &[u8] = include_bytes!("../data/server/rsa2048.key.der");

/// The test root, as the client trusts it.
pub static ANCHORS: LazyLock<[TrustAnchor<'static>; 1]> =
    LazyLock::new(|| [TrustAnchor::from_cert_der(CA).unwrap()]);

/// The kinds of server key the tests use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    P256,
    P384,
    Rsa,
}

pub fn chain(kind: Kind) -> &'static [&'static [u8]] {
    match kind {
        Kind::P256 => &[P256_CERT, CA],
        Kind::P384 => &[P384_CERT],
        Kind::Rsa => &[RSA_CERT],
    }
}

pub fn key(kind: Kind) -> &'static SigningKey {
    static P256: LazyLock<SigningKey> =
        LazyLock::new(|| SigningKey::from_pkcs8_der(P256_KEY).unwrap());
    static P384: LazyLock<SigningKey> =
        LazyLock::new(|| SigningKey::from_pkcs8_der(P384_KEY).unwrap());
    static RSA: LazyLock<SigningKey> =
        LazyLock::new(|| SigningKey::from_pkcs8_der(RSA_KEY).unwrap());
    match kind {
        Kind::P256 => &P256,
        Kind::P384 => &P384,
        Kind::Rsa => &RSA,
    }
}

pub fn server_config(kind: Kind) -> ServerConfig<'static> {
    ServerConfig::new(chain(kind), key(kind)).unwrap()
}

/// The credential of a key of `kind`, signing with `schemes` when given.
pub fn credential(kind: Kind, schemes: Option<&'static [SignatureScheme]>) -> Credential<'static> {
    let c = Credential::new(chain(kind), key(kind)).unwrap();
    match schemes {
        Some(s) => c.with_signing_schemes(s).unwrap(),
        None => c,
    }
}

/// A configuration of `credentials`, kept for the rest of the test run.
pub fn credentials_config(credentials: &[Credential<'static>]) -> ServerConfig<'static> {
    ServerConfig::from_credentials(Vec::leak(credentials.to_vec())).unwrap()
}

pub fn client_config() -> ClientConfig<'static> {
    ClientConfig::new().with_server_name(DnsName::new("example.com").unwrap())
}

/// Bytes that differ from call to call, standing in for the system's
/// source.
pub struct Counter(pub u8);

impl EntropySource for Counter {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        for b in buf {
            self.0 = self.0.wrapping_mul(13).wrapping_add(7);
            *b = self.0;
        }
        Ok(())
    }
}

pub type Client<'b> = client::Connection<'static, 'b, Verifier<'static>>;
pub type Server<'b> = server::Connection<'static, 'b>;

/// The four buffers of a client and a server.
pub struct Buffers {
    pub client_recv: Vec<u8>,
    pub client_send: Vec<u8>,
    pub server_recv: Vec<u8>,
    pub server_send: Vec<u8>,
}

impl Buffers {
    pub fn new() -> Self {
        Buffers {
            client_recv: vec![0; client::RECOMMENDED_BUFFER_LEN],
            client_send: vec![0; MIN_BUFFER_LEN],
            server_recv: vec![0; RECOMMENDED_BUFFER_LEN],
            server_send: vec![0; RECOMMENDED_BUFFER_LEN],
        }
    }

    pub fn connect(
        &mut self,
        client: ClientConfig<'static>,
        server: ServerConfig<'static>,
    ) -> (Client<'_>, Server<'_>) {
        let hello = ClientHello::new(client, &mut Counter(1)).unwrap();
        let check = ServerCheck::new(Verifier::new(&ANCHORS[..]), NOW);
        let c = client::Connection::new(
            hello,
            check,
            CPU,
            &mut self.client_recv,
            &mut self.client_send,
        )
        .unwrap();
        let s = server::Connection::new(
            server,
            &mut Counter(2),
            CPU,
            &mut self.server_recv,
            &mut self.server_send,
        )
        .unwrap();
        (c, s)
    }
}

/// Moves the bytes each side has to send to the other until neither has
/// any. A server that fails still sends its alert; the client's error
/// is returned first, then the server's.
pub fn pump(c: &mut Client<'_>, s: &mut Server<'_>) -> Result<(), (&'static str, Error)> {
    let mut server_error = None;
    loop {
        let mut moved = false;
        while !c.send_buf().is_empty() && !s.recv_buf().is_empty() {
            let n = c.send_buf().len().min(s.recv_buf().len());
            let bytes = c.send_buf()[..n].to_vec();
            c.send_ack(n).map_err(|e| ("client", e))?;
            s.recv_buf()[..n].copy_from_slice(&bytes);
            if let Err(e) = s.recv_ack(n) {
                server_error.get_or_insert(("server", e));
            }
            moved = true;
        }
        while !s.send_buf().is_empty() && !c.recv_buf().is_empty() {
            let n = s.send_buf().len().min(c.recv_buf().len());
            let bytes = s.send_buf()[..n].to_vec();
            s.send_ack(n).map_err(|e| ("server", e))?;
            c.recv_buf()[..n].copy_from_slice(&bytes);
            c.recv_ack(n).map_err(|e| ("client", e))?;
            moved = true;
        }
        if !moved {
            return server_error.map_or(Ok(()), Err);
        }
    }
}

/// Takes everything the server has to send.
pub fn drain_server(s: &mut Server<'_>) -> Vec<u8> {
    let out = s.send_buf().to_vec();
    s.send_ack(out.len()).unwrap();
    out
}

/// Hands `bytes` to the server; stops at the first error.
pub fn feed_server(s: &mut Server<'_>, bytes: &[u8]) -> Result<(), Error> {
    s.recv_buf()[..bytes.len()].copy_from_slice(bytes);
    s.recv_ack(bytes.len())
}

/// Writes `data` from the server as application data.
pub fn server_write(s: &mut Server<'_>, mut data: &[u8]) {
    while !data.is_empty() {
        let room = s.write_plain().unwrap();
        let n = room.len().min(data.len());
        room[..n].copy_from_slice(&data[..n]);
        s.encrypt_in_place(n).unwrap();
        data = &data[n..];
    }
}

/// Reads all the application data the server holds.
pub fn server_read(s: &mut Server<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    while !s.read_plain().is_empty() {
        let data = s.read_plain().to_vec();
        s.read_ack(data.len()).unwrap();
        out.extend(data);
    }
    out
}
