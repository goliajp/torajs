//! The command line of the example.

use std::fs;

use torajs_tls::{CipherSuite, NamedGroup};

use super::io_err;

pub(crate) struct Args {
    pub(crate) addr: String,
    pub(crate) key: Vec<u8>,
    pub(crate) certs: Vec<Vec<u8>>,
    pub(crate) alpn: Vec<Vec<u8>>,
    pub(crate) groups: Vec<NamedGroup>,
    pub(crate) suites: Vec<CipherSuite>,
    pub(crate) echo: bool,
    pub(crate) count: Option<usize>,
}

pub(crate) fn parse_args() -> Result<Args, String> {
    let usage = "usage: serve <host:port> <key.der> <cert.der>... \
                 [--alpn a,b] [--groups x25519,p256,p384] \
                 [--suites aes128gcm,aes256gcm,chacha20] [--echo] [--count n]";
    let mut args = std::env::args().skip(1);
    let (Some(addr), Some(key)) = (args.next(), args.next()) else {
        return Err(usage.into());
    };
    let mut parsed = Args {
        addr,
        key: fs::read(&key).map_err(io_err)?,
        certs: Vec::new(),
        alpn: Vec::new(),
        groups: Vec::new(),
        suites: Vec::new(),
        echo: false,
        count: None,
    };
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
            "--echo" => parsed.echo = true,
            "--count" => {
                let n = args.next().ok_or(usage)?;
                parsed.count = Some(n.parse().map_err(|_| usage)?);
            }
            path => parsed.certs.push(fs::read(path).map_err(io_err)?),
        }
    }
    Ok(parsed)
}
