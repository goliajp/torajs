//! Serves HTTPS over TLS 1.3 with one certificate chain or more, one
//! connection at a time.
//!
//! ```text
//! cargo run --release -p torajs-tls --example serve -- \
//!     <host:port> <key.der> <cert.der>... [--credential <key.der> <cert.der>...]...
//!     [--alpn h2,http/1.1] [--groups p256,x25519]
//!     [--suites aes128gcm,aes256gcm,chacha20] [--echo] [--count n]
//!     [--client-ca <ca.der> [--client-auth request|require]]
//! ```
//!
//! The key is an unencrypted PKCS #8 key in DER, the certificates DER
//! with the end-entity certificate first. Each `--credential` starts
//! another key, and the certificates after it are its chain; for each
//! client the server takes the first credential, in the order given,
//! that signs with a scheme the client accepts. With `--client-ca` the
//! server asks each client for a certificate and checks it against that
//! trust anchor at the system clock's time: `require` (the default)
//! refuses a client that sends none, `request` lets it go on
//! unauthenticated. For each connection the server completes the
//! handshake, reads the request up to its blank line (or the client's
//! `close_notify`), answers `200 OK` with a short body, and sends
//! `close_notify`; for `GET /keyupdate` it first sends a `KeyUpdate`
//! that asks the client to update too. With `--echo` it instead sends
//! every record of application data back as it arrives, until the
//! client's `close_notify`. After its own `close_notify` it reads on
//! until the client's, so that unread data does not turn the socket's
//! close into a reset; after the alert of a failed connection it
//! likewise reads and drops what the client sends until it closes. A
//! read that waits longer than ten seconds fails the connection.
//!
//! It prints one `key: value` line per fact of each connection: the
//! cipher suite, the group, whether it asked for a retry, the credential
//! (`0` for the first), the signature scheme, the server name, the ALPN
//! protocol, the scheme the client's `CertificateVerify` used (`-` for
//! no client certificate), and the request line, or the error. A failed
//! connection does not stop the server. It stops after `--count`
//! connections (default: never).
//!
//! `run-tlsfuzzer.sh` next to this file runs the tlsfuzzer TLS 1.3
//! scripts against it as `tlsfuzzer.json` configures them.

mod args;
mod link;

use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::Error;
use torajs_tls::server::{
    ClientAuth, ClientCheck, Connection, Credential, KeyUpdateRequest, RECOMMENDED_BUFFER_LEN,
    ServerConfig,
};
use torajs_tls::torajs_x509::{TrustAnchor, UnixTime, Verifier};

use args::{Args, ClientMode, parse_args};
use link::{Link, drain, linger, send};

/// How long one read may wait before the connection is given up, so that
/// a client that neither sends nor closes holds up no later connection.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

/// The receive buffer: four times the recommended size. Test clients
/// such as tlsfuzzer send `ClientHello`s of 60 000 bytes and more
/// (hundreds of groups, thousands of extensions), past what the
/// recommended size holds.
const RECV_BUFFER_LEN: usize = 4 * RECOMMENDED_BUFFER_LEN;

struct OsEntropy(File);

impl EntropySource for OsEntropy {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        self.0.read_exact(buf).map_err(|_| EntropyError)
    }
}

fn main() -> ExitCode {
    match parse_args().and_then(|args| run(&args)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn tls(e: Error) -> String {
    format!("tls error: {e:?}: {e}")
}

fn io_err(e: io::Error) -> String {
    format!("i/o error: {e}")
}

fn run(args: &Args) -> Result<(), String> {
    let keys = args.keys()?;
    let chains = args.chains();
    let credentials = chains
        .iter()
        .zip(&keys)
        .map(|(chain, key)| Credential::new(chain, key))
        .collect::<Result<Vec<_>, _>>()
        .map_err(tls)?;
    let alpn: Vec<&[u8]> = args.alpn.iter().map(Vec::as_slice).collect();
    let mut config = ServerConfig::from_credentials(&credentials)
        .map_err(tls)?
        .with_alpn(&alpn)
        .map_err(tls)?;
    if !args.groups.is_empty() {
        config = config.with_groups(&args.groups).map_err(tls)?;
    }
    if !args.suites.is_empty() {
        config = config.with_cipher_suites(&args.suites).map_err(tls)?;
    }
    let anchors = match &args.client_ca {
        Some(der) => {
            vec![TrustAnchor::from_cert_der(der).map_err(|e| format!("--client-ca: {e:?}"))?]
        }
        None => Vec::new(),
    };
    let verifier = Verifier::new(&anchors);
    let client = args
        .client_ca
        .as_ref()
        .map(|_| (&verifier, args.client_auth));
    let mut entropy = OsEntropy(File::open("/dev/urandom").map_err(io_err)?);
    let listener = TcpListener::bind(&args.addr).map_err(io_err)?;
    println!("listening: {}", listener.local_addr().map_err(io_err)?);
    let mut served = 0;
    while args.count.is_none_or(|n| served < n) {
        let (sock, peer) = listener.accept().map_err(io_err)?;
        served += 1;
        println!("connection: {served} from {peer}");
        match connection(config, client, &mut entropy, sock, args.echo)? {
            Ok(line) => println!("request: {line}"),
            Err(why) => println!("error: {why}"),
        }
        io::stdout().flush().map_err(io_err)?;
    }
    Ok(())
}

/// Serves one connection on `sock`: the request line, or why the
/// connection failed, after its alert went out if it could. The outer
/// error stops the server.
/// With `client`, the server asks for a client certificate and checks
/// it with that verifier in that mode.
fn connection(
    config: ServerConfig<'_>,
    client: Option<(&Verifier<'_>, ClientMode)>,
    entropy: &mut impl EntropySource,
    sock: TcpStream,
    echo: bool,
) -> Result<Result<String, String>, String> {
    sock.set_read_timeout(Some(READ_TIMEOUT)).map_err(io_err)?;
    let (mut recv, mut send) = (
        vec![0u8; RECV_BUFFER_LEN],
        vec![0u8; RECOMMENDED_BUFFER_LEN],
    );
    let cpu = CpuFeatures::compile_time();
    let Some((verifier, mode)) = client else {
        let conn = Connection::new(config, entropy, cpu, &mut recv, &mut send).map_err(tls)?;
        return Ok(finish(Link { conn, sock }, echo));
    };
    let check = match mode {
        ClientMode::Request => ClientCheck::optional(verifier, now()?),
        ClientMode::Require => ClientCheck::required(verifier, now()?),
    };
    let conn = Connection::with_client_check(config, check, entropy, cpu, &mut recv, &mut send)
        .map_err(tls)?;
    Ok(finish(Link { conn, sock }, echo))
}

fn now() -> Result<UnixTime, String> {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    Ok(UnixTime::from_secs(since.as_secs()))
}

/// Serves the connection; on failure lets its alert go out if it can.
fn finish<A: ClientAuth>(mut link: Link<'_, '_, A>, echo: bool) -> Result<String, String> {
    let served = serve(&mut link, echo);
    // the connection has failed already; the alert goes out if it can
    if served.is_err() && link.flush().is_ok() && link.conn.error().is_some() {
        linger(&mut link.sock);
    }
    served
}

fn serve<A: ClientAuth>(link: &mut Link<'_, '_, A>, echo: bool) -> Result<String, String> {
    while link.conn.is_handshaking() {
        if !link.exchange()? {
            return Err("end of stream during the handshake".into());
        }
    }
    show_handshake(&link.conn);
    let line = if echo {
        echo_records(link)?
    } else {
        answer_request(link)?
    };
    link.conn.close().map_err(tls)?;
    link.flush()?;
    drain(link)?;
    Ok(line)
}

fn show_handshake<A: ClientAuth>(c: &Connection<'_, '_, A>) {
    let show = |v: Option<String>| v.unwrap_or_else(|| "-".into());
    println!(
        "cipher_suite: {}",
        show(c.cipher_suite().map(|s| s.to_string()))
    );
    println!(
        "group: {}",
        show(c.key_exchange_group().map(|g| g.to_string()))
    );
    println!("hello_retry: {}", c.hello_retried());
    println!(
        "credential: {}",
        show(c.credential_index().map(|i| i.to_string()))
    );
    println!(
        "signature_scheme: {}",
        show(c.signature_scheme().map(|s| s.to_string()))
    );
    println!("server_name: {}", c.server_name().unwrap_or("-"));
    let alpn = c.alpn().map(|p| String::from_utf8_lossy(p).into_owned());
    println!("alpn: {}", show(alpn));
    println!(
        "client_signature_scheme: {}",
        show(c.peer_signature_scheme().map(|s| s.to_string()))
    );
}

/// Reads the request up to its blank line and answers it; returns the
/// request line.
fn answer_request<A: ClientAuth>(link: &mut Link<'_, '_, A>) -> Result<String, String> {
    let mut request = Vec::new();
    while !request.windows(4).any(|w| w == b"\r\n\r\n") && !link.conn.peer_closed() {
        let plain = link.conn.read_plain();
        if !plain.is_empty() {
            request.extend_from_slice(plain);
            let n = plain.len();
            link.conn.read_ack(n).map_err(tls)?;
        } else if !link.exchange()? {
            break;
        }
    }
    let line = request.split(|&b| b == b'\r').next().unwrap_or_default();
    let line = String::from_utf8_lossy(line).into_owned();
    if line.starts_with("GET /keyupdate ") {
        link.conn
            .key_update(KeyUpdateRequest::Requested)
            .map_err(tls)?;
    }

    let body = "hello from torajs-tls\n";
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    send(link, response.as_bytes())?;
    Ok(line)
}

/// Sends each record of application data back as it arrives, until the
/// client's `close_notify`; returns how many bytes went back.
fn echo_records<A: ClientAuth>(link: &mut Link<'_, '_, A>) -> Result<String, String> {
    let mut total = 0;
    let mut record = Vec::new();
    while !link.conn.peer_closed() {
        let plain = link.conn.read_plain();
        if !plain.is_empty() {
            record.clear();
            record.extend_from_slice(plain);
            link.conn.read_ack(record.len()).map_err(tls)?;
            send(link, &record)?;
            total += record.len();
        } else if !link.exchange()? {
            break;
        }
    }
    Ok(format!("echoed {total} bytes"))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
