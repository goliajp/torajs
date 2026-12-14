//! TCP over IPv4: the socket calls a poll loop is built from. Every
//! socket made or accepted here is non-blocking, closed on exec, and
//! answers a write whose peer has gone with `EPIPE` instead of raising
//! `SIGPIPE`. The per-OS halves sit in `net/darwin.rs` and
//! `net/linux.rs`; both are raw system calls only.
//!
//! Nothing here keeps state between calls.

use crate::Errno;
use crate::arch::{syscall3, syscall6};
use crate::safe::decode;
use crate::sysno::*;

#[cfg(target_os = "macos")]
mod darwin;
#[cfg(target_os = "macos")]
use darwin as os;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

/// The errors a caller of this module tells apart: a connect still in
/// progress, an address already bound, an address that is not available,
/// a refused or reset connection, and a connection that failed while it
/// waited to be accepted (the listener itself is fine). A descriptor that is not ready answers [`crate::spawn::EAGAIN`].
pub const EINPROGRESS: i32 = os::EINPROGRESS;
pub const EADDRINUSE: i32 = os::EADDRINUSE;
pub const EADDRNOTAVAIL: i32 = os::EADDRNOTAVAIL;
pub const ECONNREFUSED: i32 = os::ECONNREFUSED;
pub const ECONNRESET: i32 = os::ECONNRESET;
pub const ECONNABORTED: i32 = os::ECONNABORTED;
pub const EPROTO: i32 = os::EPROTO;
/// The remaining ways a connection fails that a caller only names:
/// the network or the host cannot be reached, the peer never
/// answered, or the socket is not connected.
pub const ENETDOWN: i32 = os::ENETDOWN;
pub const ENETUNREACH: i32 = os::ENETUNREACH;
pub const ENOTCONN: i32 = os::ENOTCONN;
pub const ETIMEDOUT: i32 = os::ETIMEDOUT;
pub const EHOSTUNREACH: i32 = os::EHOSTUNREACH;

const AF_INET: i64 = 2;
const SOCK_STREAM: i64 = 1;

/// `sizeof(struct sockaddr_in)` on both systems.
const SOCKADDR_IN_LEN: usize = 16;

/// Which direction [`shutdown`] closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shutdown {
    Read,
    Write,
    Both,
}

/// How [`connect_nonblock`] left the socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connect {
    /// Connected already (a loopback peer can accept at once).
    Done,
    /// Writable once the handshake ends; [`connect_result`] then says
    /// how it ended.
    InProgress,
}

/// A new IPv4 stream socket.
#[inline]
pub fn socket_tcp_v4() -> Result<i32, Errno> {
    os::socket(AF_INET, SOCK_STREAM)
}

/// `SO_REUSEADDR`: bind a port whose earlier connections are still in
/// `TIME_WAIT`.
#[inline]
pub fn set_reuseaddr(fd: i32) -> Result<(), Errno> {
    set_int_option(fd, os::SOL_SOCKET, os::SO_REUSEADDR, 1)
}

/// Bind `fd` to `addr:port`; port 0 lets the kernel pick one, which
/// [`getsockname_port`] then reads.
#[inline]
pub fn bind_v4(fd: i32, addr: [u8; 4], port: u16) -> Result<(), Errno> {
    let sa = os::sockaddr_in(addr, port);
    let len = SOCKADDR_IN_LEN as i64;
    decode(unsafe { syscall3(SYS_BIND, fd as i64, sa.as_ptr() as i64, len) }).map(|_| ())
}

#[inline]
pub fn listen(fd: i32, backlog: i32) -> Result<(), Errno> {
    decode(unsafe { syscall3(SYS_LISTEN, fd as i64, backlog as i64, 0) }).map(|_| ())
}

/// The next pending connection on listening socket `fd`, or `None`
/// when there is none yet (`EAGAIN`).
#[inline]
pub fn accept_nonblock(fd: i32) -> Result<Option<i32>, Errno> {
    match os::accept(fd) {
        Ok(conn) => Ok(Some(conn)),
        Err(Errno(e)) if e == crate::spawn::EAGAIN => Ok(None),
        Err(e) => Err(e),
    }
}

/// Start connecting `fd` to `addr:port` without waiting for the
/// handshake.
#[inline]
pub fn connect_nonblock(fd: i32, addr: [u8; 4], port: u16) -> Result<Connect, Errno> {
    let sa = os::sockaddr_in(addr, port);
    let len = SOCKADDR_IN_LEN as i64;
    match decode(unsafe { syscall3(SYS_CONNECT, fd as i64, sa.as_ptr() as i64, len) }) {
        Ok(_) => Ok(Connect::Done),
        Err(Errno(e)) if e == EINPROGRESS => Ok(Connect::InProgress),
        Err(e) => Err(e),
    }
}

/// How a connect that answered [`Connect::InProgress`] ended, read
/// (and cleared) from `SO_ERROR` once the socket polls writable.
#[inline]
pub fn connect_result(fd: i32) -> Result<(), Errno> {
    let mut err = 0i32;
    let mut len = size_of::<i32>() as u32;
    let raw = unsafe {
        syscall6(
            SYS_GETSOCKOPT,
            fd as i64,
            os::SOL_SOCKET,
            os::SO_ERROR,
            &mut err as *mut i32 as i64,
            &mut len as *mut u32 as i64,
            0,
        )
    };
    decode(raw)?;
    if err == 0 { Ok(()) } else { Err(Errno(err)) }
}

/// The local port `fd` is bound to.
#[inline]
pub fn getsockname_port(fd: i32) -> Result<u16, Errno> {
    address_v4(fd, Name::Local).map(|(_, port)| port)
}

/// Which end of a socket [`address_v4`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    /// The address `fd` is bound to (`getsockname`).
    Local,
    /// The address of the peer `fd` is connected to (`getpeername`);
    /// `ENOTCONN` before the handshake ended or once the peer reset it.
    Peer,
}

/// The IPv4 address and port of one end of `fd`. Both systems lay the
/// port (big-endian) at bytes 2..4 and the address at 4..8.
#[inline]
pub fn address_v4(fd: i32, end: Name) -> Result<([u8; 4], u16), Errno> {
    let mut sa = [0u8; SOCKADDR_IN_LEN];
    let mut len = SOCKADDR_IN_LEN as u32;
    let call = match end {
        Name::Local => SYS_GETSOCKNAME,
        Name::Peer => SYS_GETPEERNAME,
    };
    let (buf, at) = (sa.as_mut_ptr() as i64, &mut len as *mut u32 as i64);
    decode(unsafe { syscall3(call, fd as i64, buf, at) })?;
    Ok((
        [sa[4], sa[5], sa[6], sa[7]],
        u16::from_be_bytes([sa[2], sa[3]]),
    ))
}

#[inline]
pub fn shutdown(fd: i32, how: Shutdown) -> Result<(), Errno> {
    // SHUT_RD / SHUT_WR / SHUT_RDWR, the same on both systems
    let how = match how {
        Shutdown::Read => 0,
        Shutdown::Write => 1,
        Shutdown::Both => 2,
    };
    decode(unsafe { syscall3(SYS_SHUTDOWN, fd as i64, how, 0) }).map(|_| ())
}

/// Write to a connected socket; a peer that has gone answers `EPIPE`.
/// Reads are plain [`crate::read`].
#[inline]
pub fn send(fd: i32, buf: &[u8]) -> Result<usize, Errno> {
    os::send(fd, buf)
}

#[inline]
fn set_int_option(fd: i32, level: i64, name: i64, value: i32) -> Result<(), Errno> {
    let raw = unsafe {
        syscall6(
            SYS_SETSOCKOPT,
            fd as i64,
            level,
            name,
            &value as *const i32 as i64,
            size_of::<i32>() as i64,
            0,
        )
    };
    decode(raw).map(|_| ())
}

#[cfg(test)]
mod tests;
