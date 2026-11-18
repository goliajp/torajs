//! The server side of the shim: its credentials, its connection and the
//! checks it makes once the handshake is done.

use std::cell::RefCell;
use std::fs::{self, File};
use std::net::TcpStream;

use torajs_tls::server::{
    self, ClientAuth, ClientCertVerifier, ClientCheck, Credential, ServerConfig, SigningKey,
};
use torajs_tls::torajs_x509::pkcs8::OneAsymmetricKey;
use torajs_tls::torajs_x509::{Cert, UnixTime};
use torajs_tls::{Rejection, SignatureScheme};

use crate::flags::{Flags, X509};
use crate::link::{Failure, Link};
use crate::{OsEntropy, cpu_features, drive, now, pem, refusal};

/// One credential of the server, read from its files.
pub struct Loaded {
    chain: Vec<Vec<u8>>,
    key: SigningKey,
    signing_prefs: Vec<SignatureScheme>,
}

impl Loaded {
    /// Every credential of the server, in the order it prefers them.
    pub fn load_all(f: &Flags) -> Result<Vec<Self>, Failure> {
        f.server_credentials().map(Loaded::load).collect()
    }

    fn load(c: &X509) -> Result<Self, Failure> {
        let (Some(cert_file), Some(key_file)) = (&c.cert_file, &c.key_file) else {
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
        Ok(Loaded {
            chain,
            key,
            signing_prefs: c.signing_prefs.clone(),
        })
    }
}

pub fn run_server(f: &Flags, sock: TcpStream, loaded: &[Loaded]) -> Result<(), Failure> {
    let chains: Vec<Vec<&[u8]>> = loaded
        .iter()
        .map(|l| l.chain.iter().map(Vec::as_slice).collect())
        .collect();
    let mut credentials = Vec::with_capacity(loaded.len());
    for (l, chain) in loaded.iter().zip(&chains) {
        let mut credential = Credential::new(chain, &l.key)?;
        if !l.signing_prefs.is_empty() {
            credential = credential.with_signing_schemes(&l.signing_prefs)?;
        }
        credentials.push(credential);
    }
    // a server that refuses every protocol fails the handshake with
    // no_application_protocol, the property -reject-alpn tests; the crate
    // has one path to that alert, no protocol in common, which a name no
    // client lists takes
    let alpn: Vec<&[u8]> = if f.reject_alpn {
        vec![&[0u8][..]]
    } else {
        f.select_alpn.iter().map(Vec::as_slice).collect()
    };
    let mut config = ServerConfig::from_credentials(&credentials)?.with_alpn(&alpn)?;
    if !f.groups.is_empty() {
        config = config.with_groups(&f.groups)?;
    }
    let mut entropy = OsEntropy(File::open("/dev/urandom")?);
    let (mut recv, mut send) = (
        vec![0u8; server::RECOMMENDED_BUFFER_LEN],
        vec![0u8; server::RECOMMENDED_BUFFER_LEN],
    );
    let mut sigalgs = [0u16; 64];
    let cpu = cpu_features();
    if !f.client_auth() {
        let mut conn = server::Connection::new(config, &mut entropy, cpu, &mut recv, &mut send)?;
        set_up(&mut conn, f, &mut sigalgs)?;
        return serve(Link::new(conn, sock, f.async_io, cpu), f, None);
    }
    let names: Vec<&[u8]> = f.client_ca_list.iter().map(Vec::as_slice).collect();
    let verifier = ShimClientVerifier {
        refuse: f.verify_fail,
        custom: f.custom_verify,
        chain: RefCell::new(Vec::new()),
    };
    // -verify-peer wins over -require-any-client-certificate, as in
    // BoringSSL; the check after the handshake still wants a certificate
    let check = if f.verify_peer {
        ClientCheck::optional(&verifier, now()?)
    } else {
        ClientCheck::required(&verifier, now()?)
    };
    let check = if f.verify_prefs.is_empty() {
        check
    } else {
        check.with_signature_schemes(&f.verify_prefs)?
    };
    let check = check.with_certificate_authorities(&names)?;
    let mut conn = server::Connection::with_client_check(
        config,
        check,
        &mut entropy,
        cpu,
        &mut recv,
        &mut send,
    )?;
    set_up(&mut conn, f, &mut sigalgs)?;
    serve(Link::new(conn, sock, f.async_io, cpu), f, Some(&verifier))
}

/// Applies the flags that act on the connection rather than on its
/// configuration.
fn set_up<'b, A: ClientAuth>(
    conn: &mut server::Connection<'_, 'b, A>,
    f: &Flags,
    sigalgs: &'b mut [u16],
) -> Result<(), Failure> {
    if let Some(len) = f.max_send_fragment {
        conn.set_max_send_fragment(len)?;
    }
    if !f.expect_peer_verify_prefs.is_empty() {
        conn.keep_peer_signature_algorithms(sigalgs)?;
    }
    Ok(())
}

fn serve<A: ClientAuth>(
    mut link: Link<server::Connection<'_, '_, A>>,
    f: &Flags,
    verifier: Option<&ShimClientVerifier>,
) -> Result<(), Failure> {
    let result = drive(&mut link, f, |conn, f| check_server(conn, f, verifier));
    if result.is_err() {
        link.flush_after_failure();
    }
    result
}

/// Accepts every client chain and keeps a copy of it, or refuses every
/// chain with `-verify-fail`, as BoringSSL's test callbacks do.
struct ShimClientVerifier {
    refuse: bool,
    custom: bool,
    /// The chain accepted, end entity first.
    chain: RefCell<Vec<Vec<u8>>>,
}

impl ClientCertVerifier for ShimClientVerifier {
    fn verify_client_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        _now: UnixTime,
    ) -> Result<(), Rejection> {
        if self.refuse {
            return Err(refusal(self.custom));
        }
        let mut chain = self.chain.borrow_mut();
        chain.push(end_entity.der().to_vec());
        chain.extend(intermediates.iter().map(|c| c.to_vec()));
        Ok(())
    }
}

fn check_server<A: ClientAuth>(
    conn: &server::Connection<'_, '_, A>,
    f: &Flags,
    verifier: Option<&ShimClientVerifier>,
) -> Result<(), Failure> {
    if let Some(expected) = f.expect_selected_credential {
        let chosen = conn.credential_index().map(|i| f.credential_number(i));
        if chosen != Some(expected) {
            return Err(Failure::Shim(format!(
                "credential {chosen:?} was chosen, expected {expected}"
            )));
        }
    }
    let scheme = conn.peer_signature_scheme();
    if f.require_client_cert && scheme.is_none() {
        return Err(Failure::Shim("no client certificate".into()));
    }
    if let Some(expected) = f.expect_peer_signature
        && scheme.map(|s| s.code()) != Some(expected)
    {
        return Err(Failure::Shim(format!(
            "peer signature scheme {scheme:?}, expected {expected:#06x}"
        )));
    }
    if let Some(file) = &f.expect_peer_cert_file {
        let expected = pem::decode(&fs::read(file)?, "CERTIFICATE").map_err(Failure::Shim)?;
        let received = verifier
            .map(|v| v.chain.borrow().clone())
            .unwrap_or_default();
        if received != expected {
            return Err(Failure::Shim(format!(
                "received a chain of {} certificates, not the {} of {file}",
                received.len(),
                expected.len()
            )));
        }
    }
    // BoringSSL compares the whole list, in order
    if !f.expect_peer_verify_prefs.is_empty()
        && conn.peer_signature_algorithms() != f.expect_peer_verify_prefs
    {
        return Err(Failure::Shim(format!(
            "peer verify prefs {:04x?}, expected {:04x?}",
            conn.peer_signature_algorithms(),
            f.expect_peer_verify_prefs
        )));
    }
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
