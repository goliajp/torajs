//! The connection with its socket, and the moves that only pass bytes
//! between them.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};

use torajs_tls::server::{ClientAuth, Connection};

use super::{io_err, tls};

/// The connection and its socket.
pub(crate) struct Link<'c, 'b, A: ClientAuth> {
    pub(crate) conn: Connection<'c, 'b, A>,
    pub(crate) sock: TcpStream,
}

impl<A: ClientAuth> Link<'_, '_, A> {
    pub(crate) fn flush(&mut self) -> Result<(), String> {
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
    pub(crate) fn exchange(&mut self) -> Result<bool, String> {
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

/// After the alert of a failed connection: closes the writing side and
/// drops what the client still sends until it closes, so that unread
/// data does not turn the close into a reset that meets a client still
/// writing, as one sending a long message does, before it reads the
/// alert.
pub(crate) fn linger(sock: &mut TcpStream) {
    let _ = sock.shutdown(Shutdown::Write);
    let mut sink = [0u8; 1 << 14];
    while matches!(sock.read(&mut sink), Ok(n) if n > 0) {}
}

pub(crate) fn send<A: ClientAuth>(
    link: &mut Link<'_, '_, A>,
    mut data: &[u8],
) -> Result<(), String> {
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
pub(crate) fn drain<A: ClientAuth>(link: &mut Link<'_, '_, A>) -> Result<(), String> {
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
