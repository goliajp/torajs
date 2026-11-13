//! A [`Connection`] over a blocking TCP socket.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::TcpStream;

use torajs_tls::Error;
use torajs_tls::client::{Connection, ServerCertVerifier};
use torajs_tls::torajs_crypto::cpu::{CpuFeatures, Feature};

/// Why a shim run failed.
#[derive(Debug)]
pub enum Failure {
    Tls(Error),
    Io(io::Error),
    Shim(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Tls(e) => write!(f, "tls error: {e:?}: {e}"),
            Failure::Io(e) => write!(f, "i/o error: {e}"),
            Failure::Shim(s) => write!(f, "shim error: {s}"),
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

pub struct Link<'c, 'b, V> {
    pub conn: Connection<'c, 'b, V>,
    sock: TcpStream,
    /// Moves one byte per socket call, so that every record and message
    /// arrives and leaves in pieces.
    async_io: bool,
    cpu: CpuFeatures,
}

impl<'c, 'b, V: ServerCertVerifier> Link<'c, 'b, V> {
    pub fn new(
        conn: Connection<'c, 'b, V>,
        sock: TcpStream,
        async_io: bool,
        cpu: CpuFeatures,
    ) -> Self {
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
    /// alert, as far as the socket takes it.
    pub fn flush_after_failure(&mut self) {
        // the run has failed already; a second error adds nothing
        let _ = self.flush();
    }
}
