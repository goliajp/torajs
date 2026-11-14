//! Serves HTTPS over TLS 1.3 with one certificate chain, one connection
//! at a time.
//!
//! ```text
//! cargo run --release -p torajs-tls --example serve -- \
//!     <host:port> <key.der> <cert.der>... [--alpn h2,http/1.1] [--groups p256,x25519] [--count n]
//! ```
//!
//! The key is an unencrypted PKCS #8 key in DER, the certificates DER
//! with the end-entity certificate first. For each connection the
//! server completes the handshake, reads the request up to its blank
//! line (or the client's `close_notify`), answers `200 OK` with a short
//! body, and sends `close_notify`. It prints one `key: value` line per
//! fact of each connection: the cipher suite, the group, whether it
//! asked for a retry, the signature scheme, the server name, the ALPN
//! protocol, and the request line, or the error. It stops after
//! `--count` connections (default: never).

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::server::{Connection, RECOMMENDED_BUFFER_LEN, ServerConfig, SigningKey};
use torajs_tls::{Error, NamedGroup};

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
    count: Option<usize>,
}

fn parse_args() -> Result<Args, String> {
    let usage = "usage: serve <host:port> <key.der> <cert.der>... \
                 [--alpn a,b] [--groups x25519,p256,p384] [--count n]";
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
    let mut entropy = OsEntropy(File::open("/dev/urandom").map_err(io_err)?);
    let listener = TcpListener::bind(&args.addr).map_err(io_err)?;
    println!("listening: {}", listener.local_addr().map_err(io_err)?);
    let mut served = 0;
    while args.count.is_none_or(|n| served < n) {
        let (sock, peer) = listener.accept().map_err(io_err)?;
        served += 1;
        println!("connection: {served} from {peer}");
        let (mut recv, mut send) = (
            vec![0u8; RECOMMENDED_BUFFER_LEN],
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
        match serve(&mut link) {
            Ok(line) => println!("request: {line}"),
            Err(why) => {
                // the connection has failed already; the alert goes out if
                // it can
                let _ = link.flush();
                println!("error: {why}");
            }
        }
        io::stdout().flush().map_err(io_err)?;
    }
    Ok(())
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

fn serve(link: &mut Link<'_, '_>) -> Result<String, String> {
    while link.conn.is_handshaking() {
        if !link.exchange()? {
            return Err("end of stream during the handshake".into());
        }
    }
    let c = &link.conn;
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

    let body = "hello from torajs-tls\n";
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut data = response.as_bytes();
    while !data.is_empty() {
        let room = link.conn.write_plain().map_err(tls)?;
        let n = room.len().min(data.len());
        room[..n].copy_from_slice(&data[..n]);
        link.conn.encrypt_in_place(n).map_err(tls)?;
        data = &data[n..];
        link.flush()?;
    }
    link.conn.close().map_err(tls)?;
    link.flush()?;
    Ok(line)
}
