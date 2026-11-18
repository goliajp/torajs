//! The server side of the shim: its credential, its connection and the
//! checks it makes once the handshake is done.

use std::fs::{self, File};
use std::net::TcpStream;

use torajs_tls::server::{self, ServerConfig, SigningKey};
use torajs_tls::torajs_x509::pkcs8::OneAsymmetricKey;

use crate::flags::Flags;
use crate::link::{Failure, Link};
use crate::{OsEntropy, cpu_features, drive, pem};

/// The server's default credential, from `-cert-file` and `-key-file`.
pub struct Credential {
    chain: Vec<Vec<u8>>,
    key: SigningKey,
}

impl Credential {
    pub fn load(f: &Flags) -> Result<Self, Failure> {
        let (Some(cert_file), Some(key_file)) = (&f.cert_file, &f.key_file) else {
            return Err(Failure::Shim(
                "a server needs -cert-file and -key-file".into(),
            ));
        };
        let chain = pem::decode(&fs::read(cert_file)?, "CERTIFICATE").map_err(Failure::Shim)?;
        if chain.is_empty() {
            return Err(Failure::Shim(format!(
                "no CERTIFICATE block in {cert_file}"
            )));
        }
        let keys = pem::decode(&fs::read(key_file)?, "PRIVATE KEY").map_err(Failure::Shim)?;
        let [der] = keys.as_slice() else {
            return Err(Failure::Shim(format!(
                "{} PRIVATE KEY blocks in {key_file}",
                keys.len()
            )));
        };
        // the runner writes every key as PKCS #8; one SigningKey refuses
        // is of a kind or size this crate does not sign with
        let key = SigningKey::from_pkcs8_der(der).map_err(|_| {
            Failure::Unimplemented(match OneAsymmetricKey::from_der(der) {
                Ok(_) => "server key of a kind or size SigningKey refuses".into(),
                Err(e) => format!("server key: {e:?}"),
            })
        })?;
        Ok(Credential { chain, key })
    }
}

pub fn run_server(f: &Flags, sock: TcpStream, credential: &Credential) -> Result<(), Failure> {
    let chain: Vec<&[u8]> = credential.chain.iter().map(Vec::as_slice).collect();
    let alpn: Vec<&[u8]> = f.select_alpn.iter().map(Vec::as_slice).collect();
    let mut config = ServerConfig::new(&chain, &credential.key)?.with_alpn(&alpn)?;
    if !f.groups.is_empty() {
        config = config.with_groups(&f.groups)?;
    }
    let mut entropy = OsEntropy(File::open("/dev/urandom")?);
    let (mut recv, mut send) = (
        vec![0u8; server::RECOMMENDED_BUFFER_LEN],
        vec![0u8; server::RECOMMENDED_BUFFER_LEN],
    );
    let cpu = cpu_features();
    let conn = server::Connection::new(config, &mut entropy, cpu, &mut recv, &mut send)?;
    let mut link = Link::new(conn, sock, f.async_io, cpu);
    let result = drive(&mut link, f, check_server);
    if result.is_err() {
        link.flush_after_failure();
    }
    result
}

fn check_server(conn: &server::Connection<'_, '_>, f: &Flags) -> Result<(), Failure> {
    // as BoringSSL's shim does, a server always checks that it answered
    // the protocol -select-alpn names, and none without it
    if conn.alpn() != f.select_alpn.as_deref() {
        return Err(Failure::Shim(format!(
            "ALPN {:?}, expected {:?}",
            conn.alpn(),
            f.select_alpn
        )));
    }
    if let Some(expected) = &f.expect_server_name
        && conn.server_name() != Some(expected.as_str())
    {
        return Err(Failure::Shim(format!(
            "server name {:?}, expected {expected:?}",
            conn.server_name()
        )));
    }
    Ok(())
}
