//! A client or server connection over a blocking TCP socket.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::Duration;

use torajs_tls::client::{KeyUpdateRequest, ServerCertVerifier};
use torajs_tls::server::ClientAuth;
use torajs_tls::torajs_crypto::cpu::{CpuFeatures, Feature};
use torajs_tls::{CipherSuite, Error, NamedGroup, client, server};

/// How long a failed run waits for the peer to close.
const LINGER: Duration = Duration::from_secs(10);

/// Why a shim run failed.
#[derive(Debug)]
pub enum Failure {
    Tls(Error),
    Io(io::Error),
    Shim(String),
    /// The test needs something the shim does not implement.
    Unimplemented(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Tls(e) => write!(f, "tls error: {e:?}: {e}"),
            Failure::Io(e) => write!(f, "i/o error: {e}"),
            Failure::Shim(s) => write!(f, "shim error: {s}"),
            Failure::Unimplemented(s) => write!(f, "unimplemented: {s}"),
        }
    }
}

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Failure::Tls(e)
    }
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Failure::Io(e)
    }
}

/// What the shim drives on either side of a connection: the methods the
/// client and server `Connection` share.
pub trait Endpoint {
    fn recv_buf(&mut self) -> &mut [u8];
    fn recv_ack(&mut self, len: usize) -> Result<(), Error>;
    fn send_buf(&self) -> &[u8];
    fn send_ack(&mut self, len: usize) -> Result<(), Error>;
    fn write_plain(&mut self) -> Result<&mut [u8], Error>;
    fn encrypt_in_place(&mut self, len: usize) -> Result<(), Error>;
    fn read_plain(&self) -> &[u8];
    fn read_ack(&mut self, len: usize) -> Result<(), Error>;
    fn is_handshaking(&self) -> bool;
    fn peer_closed(&self) -> bool;
    fn close(&mut self) -> Result<(), Error>;
    fn key_update(&mut self, request: KeyUpdateRequest) -> Result<(), Error>;
    fn export_keying_material(
        &self,
        label: &[u8],
        context: &[u8],
        out: &mut [u8],
    ) -> Result<(), Error>;
    fn cipher_suite(&self) -> Option<CipherSuite>;
    fn key_exchange_group(&self) -> Option<NamedGroup>;
    fn hello_retried(&self) -> bool;
    fn alpn(&self) -> Option<&[u8]>;
    /// The version the handshake settled, as the runner spells it.
    fn version(&self) -> Option<u16>;
}

macro_rules! endpoint {
    ([$($generics:tt)*] $conn:ty, $version:expr) => {
        impl<$($generics)*> Endpoint for $conn {
            fn recv_buf(&mut self) -> &mut [u8] {
                <$conn>::recv_buf(self)
            }
            fn recv_ack(&mut self, len: usize) -> Result<(), Error> {
                <$conn>::recv_ack(self, len)
            }
            fn send_buf(&self) -> &[u8] {
                <$conn>::send_buf(self)
            }
            fn send_ack(&mut self, len: usize) -> Result<(), Error> {
                <$conn>::send_ack(self, len)
            }
            fn write_plain(&mut self) -> Result<&mut [u8], Error> {
                <$conn>::write_plain(self)
            }
            fn encrypt_in_place(&mut self, len: usize) -> Result<(), Error> {
                <$conn>::encrypt_in_place(self, len)
            }
            fn read_plain(&self) -> &[u8] {
                <$conn>::read_plain(self)
            }
            fn read_ack(&mut self, len: usize) -> Result<(), Error> {
                <$conn>::read_ack(self, len)
            }
            fn is_handshaking(&self) -> bool {
                <$conn>::is_handshaking(self)
            }
            fn peer_closed(&self) -> bool {
                <$conn>::peer_closed(self)
            }
            fn close(&mut self) -> Result<(), Error> {
                <$conn>::close(self)
            }
            fn key_update(&mut self, request: KeyUpdateRequest) -> Result<(), Error> {
                <$conn>::key_update(self, request)
            }
            fn export_keying_material(
                &self,
                label: &[u8],
                context: &[u8],
                out: &mut [u8],
            ) -> Result<(), Error> {
                <$conn>::export_keying_material(self, label, context, out)
            }
            fn cipher_suite(&self) -> Option<CipherSuite> {
                <$conn>::cipher_suite(self)
            }
            fn key_exchange_group(&self) -> Option<NamedGroup> {
                <$conn>::key_exchange_group(self)
            }
            fn hello_retried(&self) -> bool {
                <$conn>::hello_retried(self)
            }
            fn alpn(&self) -> Option<&[u8]> {
                <$conn>::alpn(self)
            }
            fn version(&self) -> Option<u16> {
                $version(self)
            }
        }
    };
}

endpoint!(
    ['c, 'b, V: ServerCertVerifier] client::Connection<'c, 'b, V>,
    |c: &client::Connection<'c, 'b, V>| c.protocol_version().map(u16::from)
);
// the server speaks TLS 1.3 alone
endpoint!(
    ['c, 'b, A: ClientAuth] server::Connection<'c, 'b, A>,
    |_: &server::Connection<'c, 'b, A>| Some(0x0304)
);

pub struct Link<C> {
    pub conn: C,
    sock: TcpStream,
    /// Moves one byte per socket call, so that every record and message
    /// arrives and leaves in pieces.
    async_io: bool,
    cpu: CpuFeatures,
}

impl<C: Endpoint> Link<C> {
    pub fn new(conn: C, sock: TcpStream, async_io: bool, cpu: CpuFeatures) -> Self {
        Link {
            conn,
            sock,
            async_io,
            cpu,
        }
    }

    /// Whether the record layer runs AES in hardware, which is what
    /// `-expect-cipher-aes` and `-expect-cipher-no-aes` choose between.
    pub fn cpu_has_aes(&self) -> bool {
        self.cpu.has(Feature::Aarch64Aes) || self.cpu.has(Feature::X86Aes)
    }

    /// Sends everything the connection has queued.
    pub fn flush(&mut self) -> Result<(), Failure> {
        while !self.conn.send_buf().is_empty() {
            let out = self.conn.send_buf();
            let out = if self.async_io { &out[..1] } else { out };
            let n = self.sock.write(out)?;
            if n == 0 {
                return Err(Failure::Shim("socket write returned 0".into()));
            }
            self.conn.send_ack(n)?;
        }
        Ok(())
    }

    /// Sends what is queued, then receives once; `false` on end of
    /// stream.
    pub fn exchange(&mut self) -> Result<bool, Failure> {
        self.flush()?;
        let async_io = self.async_io;
        let room = self.conn.recv_buf();
        if room.is_empty() {
            return Err(Failure::Shim("no room to receive".into()));
        }
        let cap = if async_io { 1 } else { room.len() };
        let n = self.sock.read(&mut room[..cap])?;
        if n == 0 {
            return Ok(false);
        }
        self.conn.recv_ack(n)?;
        if self.conn.peer_closed() {
            // the close_notify a TLS 1.2 client answers with goes out best
            // effort: the runner may have closed its socket right after its
            // own, and BoringSSL's shim shuts down quietly there
            let _ = self.flush();
            return Ok(true);
        }
        self.flush()?;
        Ok(true)
    }

    /// Writes `data` as application data and sends it.
    pub fn write_all(&mut self, mut data: &[u8]) -> Result<(), Failure> {
        while !data.is_empty() {
            let room = self.conn.write_plain()?;
            if room.is_empty() {
                if self.conn.send_buf().is_empty() {
                    return Err(Failure::Shim("no room to write".into()));
                }
                self.flush()?;
                continue;
            }
            let n = room.len().min(data.len());
            room[..n].copy_from_slice(&data[..n]);
            self.conn.encrypt_in_place(n)?;
            data = &data[n..];
            self.flush()?;
        }
        Ok(())
    }

    /// Sends what the connection queued after a failure, such as its
    /// alert, as far as the socket takes it; then closes the writing
    /// side and drops what the peer still sends until it closes, so that
    /// unread data does not turn the close into a reset that meets a
    /// peer still writing its flight before it reads the alert.
    pub fn flush_after_failure(&mut self) {
        // the run has failed already; a second error adds nothing
        let _ = self.flush();
        let _ = self.sock.shutdown(Shutdown::Write);
        let _ = self.sock.set_read_timeout(Some(LINGER));
        let mut sink = [0u8; 1 << 14];
        while matches!(self.sock.read(&mut sink), Ok(n) if n > 0) {}
    }
}
