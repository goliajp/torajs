//! The command line of the example.

use std::fs;

use torajs_tls::server::SigningKey;
use torajs_tls::{CipherSuite, NamedGroup};

use super::{io_err, tls};

pub(crate) struct Args {
    pub(crate) addr: String,
    /// The credentials in the order the server tries them.
    pub(crate) credentials: Vec<CredentialFiles>,
    pub(crate) alpn: Vec<Vec<u8>>,
    pub(crate) groups: Vec<NamedGroup>,
    pub(crate) suites: Vec<CipherSuite>,
    pub(crate) echo: bool,
    pub(crate) count: Option<usize>,
    /// The trust anchor for client certificates, with `--client-ca`.
    pub(crate) client_ca: Option<Vec<u8>>,
    pub(crate) client_auth: ClientMode,
}

impl Args {
    /// The key of each credential, in order.
    pub(crate) fn keys(&self) -> Result<Vec<SigningKey>, String> {
        self.credentials
            .iter()
            .map(|c| SigningKey::from_pkcs8_der(&c.key).map_err(tls))
            .collect()
    }

    /// The chain of each credential, in order.
    pub(crate) fn chains(&self) -> Vec<Vec<&[u8]>> {
        self.credentials
            .iter()
            .map(|c| c.certs.iter().map(Vec::as_slice).collect())
            .collect()
    }
}

/// The files of one credential: the key and the chain, end-entity
/// certificate first.
pub(crate) struct CredentialFiles {
    pub(crate) key: Vec<u8>,
    pub(crate) certs: Vec<Vec<u8>>,
}

impl CredentialFiles {
    fn read(key: &str) -> Result<Self, String> {
        Ok(CredentialFiles {
            key: fs::read(key).map_err(io_err)?,
            certs: Vec::new(),
        })
    }
}

/// Whether a client must authenticate, when `--client-ca` is given.
#[derive(Clone, Copy)]
pub(crate) enum ClientMode {
    Request,
    Require,
}

pub(crate) fn parse_args() -> Result<Args, String> {
    let usage = "usage: serve <host:port> <key.der> <cert.der>... \
                 [--credential <key.der> <cert.der>...]... [--alpn a,b] [--groups x25519,p256,p384] \
                 [--suites aes128gcm,aes256gcm,chacha20] [--echo] [--count n] \
                 [--client-ca ca.der [--client-auth request|require]]";
    let mut args = std::env::args().skip(1);
    let (Some(addr), Some(key)) = (args.next(), args.next()) else {
        return Err(usage.into());
    };
    let mut current = CredentialFiles::read(&key)?;
    let mut parsed = Args {
        addr,
        credentials: Vec::new(),
        alpn: Vec::new(),
        groups: Vec::new(),
        suites: Vec::new(),
        echo: false,
        count: None,
        client_ca: None,
        client_auth: ClientMode::Require,
    };
    let mut client_auth = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--alpn" => {
                let list = args.next().ok_or(usage)?;
                parsed.alpn = list.split(',').map(|p| p.as_bytes().to_vec()).collect();
            }
            "--groups" => {
                for name in args.next().ok_or(usage)?.split(',') {
                    parsed.groups.push(match name {
                        "x25519" => NamedGroup::X25519,
                        "p256" => NamedGroup::Secp256r1,
                        "p384" => NamedGroup::Secp384r1,
                        _ => return Err(usage.into()),
                    });
                }
            }
            "--suites" => {
                for name in args.next().ok_or(usage)?.split(',') {
                    parsed.suites.push(match name {
                        "aes128gcm" => CipherSuite::Aes128GcmSha256,
                        "aes256gcm" => CipherSuite::Aes256GcmSha384,
                        "chacha20" => CipherSuite::ChaCha20Poly1305Sha256,
                        _ => return Err(usage.into()),
                    });
                }
            }
            "--credential" => {
                let next = CredentialFiles::read(&args.next().ok_or(usage)?)?;
                parsed
                    .credentials
                    .push(std::mem::replace(&mut current, next));
            }
            "--echo" => parsed.echo = true,
            "--count" => {
                let n = args.next().ok_or(usage)?;
                parsed.count = Some(n.parse().map_err(|_| usage)?);
            }
            "--client-ca" => {
                let path = args.next().ok_or(usage)?;
                parsed.client_ca = Some(fs::read(path).map_err(io_err)?);
            }
            "--client-auth" => {
                client_auth = Some(match args.next().ok_or(usage)?.as_str() {
                    "request" => ClientMode::Request,
                    "require" => ClientMode::Require,
                    _ => return Err(usage.into()),
                });
            }
            path => current.certs.push(fs::read(path).map_err(io_err)?),
        }
    }
    parsed.credentials.push(current);
    if let Some(mode) = client_auth {
        if parsed.client_ca.is_none() {
            return Err(usage.into());
        }
        parsed.client_auth = mode;
    }
    Ok(parsed)
}
