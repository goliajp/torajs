//! Serves HTTPS over TLS 1.3 with one certificate chain, one connection
//! at a time.
//!
//! ```text
//! cargo run --release -p torajs-tls --example serve -- \
//!     <host:port> <key.der> <cert.der>... [--alpn h2,http/1.1] [--groups p256,x25519]
//!     [--suites aes128gcm,aes256gcm,chacha20] [--echo] [--count n]
//! ```
//!
//! The key is an unencrypted PKCS #8 key in DER, the certificates DER
//! with the end-entity certificate first. For each connection the
//! server completes the handshake, reads the request up to its blank
//! line (or the client's `close_notify`), answers `200 OK` with a short
//! body, and sends `close_notify`; for `GET /keyupdate` it first sends a
//! `KeyUpdate` that asks the client to update too. With `--echo` it
//! instead sends every record of application data back as it arrives,
//! until the client's `close_notify`. After its own `close_notify` it
//! reads on until the client's, so that unread data does not turn the
//! socket's close into a reset; after the alert of a failed connection
//! it likewise reads and drops what the client sends until it closes. A
//! read that waits longer than ten seconds fails the connection.
//!
//! It prints one `key: value` line per fact of each connection: the
//! cipher suite, the group, whether it asked for a retry, the signature
//! scheme, the server name, the ALPN protocol, and the request line, or
//! the error. A failed connection does not stop the server. It stops
//! after `--count` connections (default: never).
//!
//! `run-tlsfuzzer.sh` next to this file runs the tlsfuzzer TLS 1.3
//! scripts against it as `tlsfuzzer.json` configures them.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::process::ExitCode;
use std::time::Duration;

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::server::{
    Connection, KeyUpdateRequest, RECOMMENDED_BUFFER_LEN, ServerConfig, SigningKey,
};
use torajs_tls::{CipherSuite, Error, NamedGroup};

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

struct Args {
    addr: String,
    key: Vec<u8>,
    certs: Vec<Vec<u8>>,
    alpn: Vec<Vec<u8>>,
    groups: Vec<NamedGroup>,
    suites: Vec<CipherSuite>,
    echo: bool,
    count: Option<usize>,
}

fn parse_args() -> Result<Args, String> {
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
    let key = SigningKey::from_pkcs8_der(&args.key).map_err(tls)?;
    let chain: Vec<&[u8]> = args.certs.iter().map(Vec::as_slice).collect();
    let alpn: Vec<&[u8]> = args.alpn.iter().map(Vec::as_slice).collect();
    let mut config = ServerConfig::new(&chain, &key)
        .map_err(tls)?
        .with_alpn(&alpn)
        .map_err(tls)?;
    if !args.groups.is_empty() {
        config = config.with_groups(&args.groups).map_err(tls)?;
    }
    if !args.suites.is_empty() {
        config = config.with_cipher_suites(&args.suites).map_err(tls)?;
    }
    let mut entropy = OsEntropy(File::open("/dev/urandom").map_err(io_err)?);
    let listener = TcpListener::bind(&args.addr).map_err(io_err)?;
    println!("listening: {}", listener.local_addr().map_err(io_err)?);
    let mut served = 0;
    while args.count.is_none_or(|n| served < n) {
        let (sock, peer) = listener.accept().map_err(io_err)?;
        served += 1;
        println!("connection: {served} from {peer}");
        sock.set_read_timeout(Some(READ_TIMEOUT)).map_err(io_err)?;
        let (mut recv, mut send) = (
            vec![0u8; RECV_BUFFER_LEN],
            vec![0u8; RECOMMENDED_BUFFER_LEN],
        );
        let conn = Connection::new(
            config,
            &mut entropy,
            CpuFeatures::compile_time(),
            &mut recv,
            &mut send,
        )
        .map_err(tls)?;
        let mut link = Link { conn, sock };
        match serve(&mut link, args.echo) {
            Ok(line) => println!("request: {line}"),
            Err(why) => {
                // the connection has failed already; the alert goes out if
                // it can
                if link.flush().is_ok() && link.conn.error().is_some() {
                    linger(&mut link.sock);
                }
                println!("error: {why}");
            }
        }
        io::stdout().flush().map_err(io_err)?;
    }
    Ok(())
}

/// After the alert of a failed connection: closes the writing side and
/// drops what the client still sends until it closes, so that unread
/// data does not turn the close into a reset that meets a client still
/// writing, as one sending a long message does, before it reads the
/// alert.
fn linger(sock: &mut TcpStream) {
    let _ = sock.shutdown(Shutdown::Write);
    let mut sink = [0u8; 1 << 14];
    while matches!(sock.read(&mut sink), Ok(n) if n > 0) {}
}

/// The connection and its socket.
struct Link<'c, 'b> {
    conn: Connection<'c, 'b>,
    sock: TcpStream,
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
        let room = self.conn.recv_buf();
        if room.is_empty() {
            return Err("no room to receive".into());
        }
        let n = self.sock.read(room).map_err(io_err)?;
        if n == 0 {
            return Ok(false);
        }
        self.conn.recv_ack(n).map_err(tls)?;
        self.flush()?;
        Ok(true)
    }
}

fn serve(link: &mut Link<'_, '_>, echo: bool) -> Result<String, String> {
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

fn show_handshake(c: &Connection<'_, '_>) {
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
        "signature_scheme: {}",
        show(c.signature_scheme().map(|s| s.to_string()))
    );
    println!("server_name: {}", c.server_name().unwrap_or("-"));
    let alpn = c.alpn().map(|p| String::from_utf8_lossy(p).into_owned());
    println!("alpn: {}", show(alpn));
}

/// Reads the request up to its blank line and answers it; returns the
/// request line.
fn answer_request(link: &mut Link<'_, '_>) -> Result<String, String> {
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
fn echo_records(link: &mut Link<'_, '_>) -> Result<String, String> {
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

fn send(link: &mut Link<'_, '_>, mut data: &[u8]) -> Result<(), String> {
    while !data.is_empty() {
        let room = link.conn.write_plain().map_err(tls)?;
        let n = room.len().min(data.len());
        room[..n].copy_from_slice(&data[..n]);
        link.conn.encrypt_in_place(n).map_err(tls)?;
        data = &data[n..];
        link.flush()?;
    }
    Ok(())
}

/// Reads and drops what the client still sends, up to its
/// `close_notify` or the end of the stream.
fn drain(link: &mut Link<'_, '_>) -> Result<(), String> {
    while !link.conn.peer_closed() {
        let n = link.conn.read_plain().len();
        if n > 0 {
            link.conn.read_ack(n).map_err(tls)?;
        } else if !link.exchange()? {
            break;
        }
    }
    Ok(())
}
