//! The Windows half of the TCP primitives. Winsock is not wired yet:
//! every call answers `ENOSYS`, as the Windows half of `spawn` does, so
//! a program that opens a socket there gets an error, never a value.
//! The signatures are those of the POSIX half.

use crate::Errno;
use crate::sysno::ENOSYS;

/// The C runtime's `<errno.h>` values.
pub const EINPROGRESS: i32 = 112;
pub const EADDRINUSE: i32 = 100;
pub const EADDRNOTAVAIL: i32 = 101;
pub const ECONNREFUSED: i32 = 107;
pub const ECONNRESET: i32 = 108;
pub const ECONNABORTED: i32 = 106;
pub const EPROTO: i32 = 134;
pub const ENETDOWN: i32 = 116;
pub const ENETUNREACH: i32 = 118;
pub const ENOTCONN: i32 = 126;
pub const ETIMEDOUT: i32 = 138;
pub const EHOSTUNREACH: i32 = 110;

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

#[inline]
pub fn socket_tcp_v4() -> Result<i32, Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub fn set_reuseaddr(_fd: i32) -> Result<(), Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub fn bind_v4(_fd: i32, _addr: [u8; 4], _port: u16) -> Result<(), Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub fn listen(_fd: i32, _backlog: i32) -> Result<(), Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub fn accept_nonblock(_fd: i32) -> Result<Option<i32>, Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub fn connect_nonblock(_fd: i32, _addr: [u8; 4], _port: u16) -> Result<Connect, Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub fn connect_result(_fd: i32) -> Result<(), Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub fn getsockname_port(_fd: i32) -> Result<u16, Errno> {
    Err(Errno(ENOSYS))
}

/// Which end of a socket [`address_v4`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    Local,
    Peer,
}

#[inline]
pub fn address_v4(_fd: i32, _end: Name) -> Result<([u8; 4], u16), Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub fn shutdown(_fd: i32, _how: Shutdown) -> Result<(), Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub fn send(_fd: i32, _buf: &[u8]) -> Result<usize, Errno> {
    Err(Errno(ENOSYS))
}
