//! Fetches `/` from an HTTPS server over TLS 1.3, with the server's
//! certificate chain checked against one root certificate.
//!
//! ```text
//! cargo run --release -p torajs-tls --example get -- \
//!     <host:port> <server name> <root.pem | root.der> [--suite aes128 | aes256 | chacha20]
//! ```
//!
//! The client sends the server name in `server_name`, offers ALPN
//! `http/1.1`, verifies the chain for that name with path building to
//! the root, sends `GET / HTTP/1.1` with `Connection: close`, reads the
//! response until the server's `close_notify` or the end of the stream,
//! and sends its own `close_notify`. It prints one `key: value` line per
//! fact: the cipher suite, the key-exchange group, whether the server
//! asked for a retry, the ALPN protocol, the status line, the length of
//! the response and whether `close_notify` came. It exits 0 on success
//! and 1 with the reason on stderr.

mod pem;

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use torajs_crypto::cpu::{CpuFeatures, Feature};
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::client::{
    ClientConfig, ClientHello, Connection, DnsName, RECOMMENDED_BUFFER_LEN, ServerCheck,
    ServerHelloMessage,
};
use torajs_tls::codec::split_handshake_message;
use torajs_tls::torajs_x509::{TrustAnchor, UnixTime, Verifier};
use torajs_tls::{CipherSuite, Error, MIN_BUFFER_LEN, NamedGroup};

struct OsEntropy(File);

impl EntropySource for OsEntropy {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        self.0.read_exact(buf).map_err(|_| EntropyError)
    }
}

struct Args {
    addr: String,
    name: String,
    root: String,
    suites: Vec<CipherSuite>,
}

fn parse_args() -> Result<Args, String> {
    let mut args = std::env::args().skip(1);
    let usage =
        "usage: get <host:port> <server name> <root.pem|root.der> [--suite aes128|aes256|chacha20]";
    let (Some(addr), Some(name), Some(root)) = (args.next(), args.next(), args.next()) else {
        return Err(usage.into());
    };
    let mut suites = Vec::new();
    while let Some(flag) = args.next() {
        let suite = match (flag.as_str(), args.next().as_deref()) {
            ("--suite", Some("aes128")) => CipherSuite::Aes128GcmSha256,
            ("--suite", Some("aes256")) => CipherSuite::Aes256GcmSha384,
            ("--suite", Some("chacha20")) => CipherSuite::ChaCha20Poly1305Sha256,
            _ => return Err(usage.into()),
        };
        suites.push(suite);
    }
    Ok(Args {
        addr,
        name,
        root,
        suites,
    })
}

fn cpu_features() -> CpuFeatures {
    let cpu = CpuFeatures::compile_time();
    #[cfg(target_arch = "x86_64")]
    {
        let mut cpu = cpu;
        for (detected, feature) in [
            (is_x86_feature_detected!("aes"), Feature::X86Aes),
            (is_x86_feature_detected!("pclmulqdq"), Feature::X86Pclmulqdq),
            (is_x86_feature_detected!("sha"), Feature::X86Sha),
            (is_x86_feature_detected!("ssse3"), Feature::X86Ssse3),
        ] {
            if detected {
                // SAFETY: the running CPU reports the feature
                cpu = unsafe { cpu.with(feature) };
            }
        }
        cpu
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = Feature::X86Aes;
        cpu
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
    let root = fs::read(&args.root).map_err(io_err)?;
    let root = pem::certificate_der(&root)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    let now = UnixTime::from_secs(now.as_secs());
    let anchor = TrustAnchor::from_root_cert_der(&root, now)
        .map_err(|e| format!("root certificate: {e:?}"))?;
    let anchors = [anchor];

    let alpn: [&[u8]; 1] = [b"http/1.1"];
    let mut config = ClientConfig::new()
        .with_server_name(DnsName::new(&args.name).map_err(tls)?)
        .with_alpn(&alpn)
        .map_err(tls)?;
    if !args.suites.is_empty() {
        config = config.with_cipher_suites(&args.suites).map_err(tls)?;
    }
    let mut entropy = OsEntropy(File::open("/dev/urandom").map_err(io_err)?);
    let hello = ClientHello::new(config, &mut entropy).map_err(tls)?;
    let check = ServerCheck::new(Verifier::new(&anchors), now);

    let sock = TcpStream::connect(&args.addr).map_err(io_err)?;
    sock.set_nodelay(true).map_err(io_err)?;
    let (mut recv, mut send) = (vec![0u8; RECOMMENDED_BUFFER_LEN], vec![0u8; MIN_BUFFER_LEN]);
    let conn = Connection::new(hello, check, cpu_features(), &mut recv, &mut send).map_err(tls)?;
    let mut link = Link {
        conn,
        sock,
        seen: Vec::new(),
    };
    let result = fetch(&mut link, &args.name);
    if result.is_err() {
        // the run has failed already; the alert goes out if it can
        let _ = link.flush();
    }
    let (group, retry) = hello_facts(&link.seen);
    println!("group: {group}");
    println!("hello_retry: {retry}");
    let response = result?;
    let status = response.split(|&b| b == b'\r').next().unwrap_or_default();
    println!("status: {}", String::from_utf8_lossy(status));
    println!("response_bytes: {}", response.len());
    Ok(())
}

/// The connection, its socket, and the bytes received before the
/// handshake ended.
struct Link<'c, 'b> {
    conn: Connection<'c, 'b, Verifier<'c>>,
    sock: TcpStream,
    seen: Vec<u8>,
}

impl Link<'_, '_> {
    fn flush(&mut self) -> Result<(), String> {
        while !self.conn.send_buf().is_empty() {
            let n = self.sock.write(self.conn.send_buf()).map_err(io_err)?;
            if n == 0 {
                return Err("socket write returned 0".into());
            }
            self.conn.send_ack(n).map_err(tls)?;
        }
        Ok(())
    }

    /// Sends what is queued, then receives once; `false` on end of
    /// stream.
    fn exchange(&mut self) -> Result<bool, String> {
        self.flush()?;
        let handshaking = self.conn.is_handshaking();
        let room = self.conn.recv_buf();
        if room.is_empty() {
            return Err("no room to receive".into());
        }
        let n = self.sock.read(room).map_err(io_err)?;
        if handshaking {
            self.seen.extend_from_slice(&room[..n]);
        }
        if n == 0 {
            return Ok(false);
        }
        self.conn.recv_ack(n).map_err(tls)?;
        self.flush()?;
        Ok(true)
    }
}

fn fetch(link: &mut Link<'_, '_>, name: &str) -> Result<Vec<u8>, String> {
    while link.conn.is_handshaking() {
        if !link.exchange()? {
            return Err("end of stream during the handshake".into());
        }
    }
    link.flush()?;
    let suite = link.conn.cipher_suite().map(|s| s.to_string());
    println!("cipher_suite: {}", suite.unwrap_or_default());
    let alpn = link.conn.alpn().map(String::from_utf8_lossy);
    println!("alpn: {}", alpn.unwrap_or_default());

    let request = format!(
        "GET / HTTP/1.1\r\nHost: {name}\r\nUser-Agent: torajs-tls-get\r\nConnection: close\r\n\r\n"
    );
    let mut data = request.as_bytes();
    while !data.is_empty() {
        let room = link.conn.write_plain().map_err(tls)?;
        let n = room.len().min(data.len());
        room[..n].copy_from_slice(&data[..n]);
        link.conn.encrypt_in_place(n).map_err(tls)?;
        data = &data[n..];
        link.flush()?;
    }

    let mut response = Vec::new();
    let mut eof = false;
    loop {
        let plain = link.conn.read_plain();
        if !plain.is_empty() {
            response.extend_from_slice(plain);
            let n = plain.len();
            link.conn.read_ack(n).map_err(tls)?;
            continue;
        }
        if link.conn.peer_closed() {
            break;
        }
        if !link.exchange()? {
            eof = true;
            break;
        }
    }
    // a stream cut before close_notify may be a truncated response
    // (RFC 8446 §6.1); nothing read so far counts as complete
    if eof {
        return Err("end of stream before close_notify".into());
    }
    println!("close_notify_received: true");
    link.conn.close().map_err(tls)?;
    link.flush()?;
    Ok(response)
}

/// The group of the server's key share and whether a
/// `HelloRetryRequest` came first, read from the unprotected handshake
/// records at the start of `seen`.
fn hello_facts(seen: &[u8]) -> (String, bool) {
    let mut handshake = Vec::new();
    let mut rest = seen;
    while rest.len() >= 5 {
        let len = usize::from(u16::from_be_bytes([rest[3], rest[4]]));
        let Some(fragment) = rest.get(5..5 + len) else {
            break;
        };
        match rest[0] {
            22 => handshake.extend_from_slice(fragment),
            23 => break,
            _ => {}
        }
        rest = &rest[5 + len..];
    }
    let (mut group, mut retry) = (None::<NamedGroup>, false);
    let mut messages = &handshake[..];
    while let Some((message, tail)) = split_handshake_message(messages) {
        match ServerHelloMessage::parse(message) {
            Ok(ServerHelloMessage::HelloRetryRequest(_)) => retry = true,
            Ok(ServerHelloMessage::ServerHello(sh)) => group = Some(sh.key_share().group()),
            Err(_) => {}
        }
        messages = tail;
    }
    let group = group.map_or_else(|| "-".to_owned(), |g| g.to_string());
    (group, retry)
}
