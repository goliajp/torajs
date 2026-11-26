//! Records one TLS 1.2 handshake and one request of the client against a
//! live server, for the captures the tests replay.
//!
//! ```text
//! cargo run -p torajs-tls --features tls12 --example record_tls12 -- \
//!     <host:port> <root.der> <request, with \r\n written as such>
//! ```
//!
//! The client offers TLS 1.2 to `example.com` with the entropy of
//! `tests/common/capture12.rs` and checks the chain at the fixed time the
//! tests use. It prints the negotiated suite, group and signature scheme,
//! then the bytes of both directions in hex, split where the handshake
//! ends: `CLIENT_HANDSHAKE`, `SERVER_HANDSHAKE`, `REQUEST`, `CLIENT_REST`,
//! `SERVER_REST` and the decrypted `RESPONSE`.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::ExitCode;

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::client::{
    ClientConfig, ClientHello, Connection, DnsName, RECOMMENDED_BUFFER_LEN, ServerCheck,
};
use torajs_tls::torajs_x509::{TrustAnchor, UnixTime, Verifier};
use torajs_tls::{MIN_BUFFER_LEN, ProtocolVersion};

/// The entropy of `tests/common/capture12.rs`.
struct Fixed(u8);

impl EntropySource for Fixed {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        for b in buf {
            self.0 = self.0.wrapping_mul(97).wrapping_add(13);
            *b = self.0;
        }
        Ok(())
    }
}

type Client<'a, 'b> = Connection<'a, 'b, Verifier<'a>>;

struct Recorder<'a, 'b> {
    conn: Client<'a, 'b>,
    sock: TcpStream,
    sent: Vec<u8>,
    received: Vec<u8>,
}

impl Recorder<'_, '_> {
    fn flush(&mut self) -> Result<(), String> {
        let bytes = self.conn.send_buf().to_vec();
        self.sock.write_all(&bytes).map_err(|e| e.to_string())?;
        self.sent.extend_from_slice(&bytes);
        self.conn.send_ack(bytes.len()).map_err(|e| e.to_string())
    }

    /// Receives once; `false` at the end of the stream.
    fn receive(&mut self) -> Result<bool, String> {
        let mut buf = [0u8; 4096];
        let n = self.sock.read(&mut buf).map_err(|e| e.to_string())?;
        self.received.extend_from_slice(&buf[..n]);
        let mut done = 0;
        while done < n {
            let room = self.conn.recv_buf();
            let k = room.len().min(n - done);
            room[..k].copy_from_slice(&buf[done..done + k]);
            self.conn.recv_ack(k).map_err(|e| format!("{e:?}"))?;
            done += k;
        }
        self.flush()?;
        Ok(n > 0)
    }

    /// Runs the handshake; the bytes of both directions until it ends.
    fn handshake(&mut self) -> Result<(Vec<u8>, Vec<u8>), String> {
        self.flush()?;
        while self.conn.is_handshaking() {
            if !self.receive()? {
                return Err("end of stream during the handshake".into());
            }
        }
        Ok((
            std::mem::take(&mut self.sent),
            std::mem::take(&mut self.received),
        ))
    }

    /// Sends the request and reads the response until the server closes.
    fn request(&mut self, request: &str) -> Result<Vec<u8>, String> {
        let room = self.conn.write_plain().map_err(|e| e.to_string())?;
        room[..request.len()].copy_from_slice(request.as_bytes());
        self.conn
            .encrypt_in_place(request.len())
            .map_err(|e| e.to_string())?;
        self.flush()?;
        let mut response = Vec::new();
        loop {
            let plain = self.conn.read_plain().to_vec();
            if !plain.is_empty() {
                response.extend_from_slice(&plain);
                self.conn.read_ack(plain.len()).map_err(|e| e.to_string())?;
                continue;
            }
            if self.conn.peer_closed() || !self.receive()? {
                break;
            }
        }
        self.flush()?;
        Ok(response)
    }

    fn report(&self, handshake: &(Vec<u8>, Vec<u8>), request: &str, response: &[u8]) {
        let show = |v: Option<String>| v.unwrap_or_default();
        println!(
            "suite {}",
            show(self.conn.cipher_suite().map(|s| s.to_string()))
        );
        println!(
            "group {}",
            show(self.conn.key_exchange_group().map(|g| g.to_string()))
        );
        println!(
            "scheme {}",
            show(self.conn.peer_signature_scheme().map(|s| s.to_string()))
        );
        println!("CLIENT_HANDSHAKE {}", hex(&handshake.0));
        println!("SERVER_HANDSHAKE {}", hex(&handshake.1));
        println!("REQUEST {}", hex(request.as_bytes()));
        println!("CLIENT_REST {}", hex(&self.sent));
        println!("SERVER_REST {}", hex(&self.received));
        println!("RESPONSE {}", hex(response));
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [addr, root, request] = &args[..] else {
        return Err("usage: record_tls12 <host:port> <root.der> <request>".into());
    };
    let root = std::fs::read(root).map_err(|e| e.to_string())?;
    let now = UnixTime::from_secs(1_800_000_000);
    let anchors =
        [TrustAnchor::from_root_cert_der(&root, now).map_err(|e| format!("root: {e:?}"))?];
    let name = DnsName::new("example.com").map_err(|e| e.to_string())?;
    let config = ClientConfig::new()
        .with_server_name(name)
        .with_min_version(ProtocolVersion::Tls12);
    let hello = ClientHello::new(config, &mut Fixed(1)).map_err(|e| e.to_string())?;
    let (mut recv, mut send) = (vec![0u8; RECOMMENDED_BUFFER_LEN], vec![0u8; MIN_BUFFER_LEN]);
    let check = ServerCheck::new(Verifier::new(&anchors), now);
    let cpu = CpuFeatures::compile_time();
    let conn =
        Connection::new(hello, check, cpu, &mut recv, &mut send).map_err(|e| e.to_string())?;
    let sock = TcpStream::connect(addr).map_err(|e| e.to_string())?;
    let mut r = Recorder {
        conn,
        sock,
        sent: Vec::new(),
        received: Vec::new(),
    };
    let handshake = r.handshake()?;
    let request = request.replace("\\r\\n", "\r\n");
    let response = r.request(&request)?;
    r.report(&handshake, &request, &response);
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
