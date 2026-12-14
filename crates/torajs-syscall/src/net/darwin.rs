//! The Darwin half of [`super`]. Constants and the `sockaddr_in`
//! layout are the SDK's `<sys/socket.h>`, `<netinet/in.h>` and
//! `<sys/errno.h>`.

use super::{SOCKADDR_IN_LEN, set_int_option};
use crate::Errno;
use crate::arch::{syscall3, syscall6};
use crate::safe::decode;
use crate::sysno::*;

pub(super) const EINPROGRESS: i32 = 36;
pub(super) const EADDRINUSE: i32 = 48;
pub(super) const EADDRNOTAVAIL: i32 = 49;
pub(super) const ECONNRESET: i32 = 54;
pub(super) const ECONNREFUSED: i32 = 61;
pub(super) const ECONNABORTED: i32 = 53;
pub(super) const EPROTO: i32 = 100;
pub(super) const ENETDOWN: i32 = 50;
pub(super) const ENETUNREACH: i32 = 51;
pub(super) const ENOTCONN: i32 = 57;
pub(super) const ETIMEDOUT: i32 = 60;
pub(super) const EHOSTUNREACH: i32 = 65;

pub(super) const SOL_SOCKET: i64 = 0xffff;
pub(super) const SO_REUSEADDR: i64 = 0x0004;
pub(super) const SO_ERROR: i64 = 0x1007;
const SO_NOSIGPIPE: i64 = 0x1022;

const F_SETFD: i64 = 2;
const FD_CLOEXEC: i64 = 1;

/// `sin_len`, `sin_family` (one byte each), `sin_port` in network
/// order, `sin_addr`, eight bytes of zero.
#[inline]
pub(super) fn sockaddr_in(addr: [u8; 4], port: u16) -> [u8; SOCKADDR_IN_LEN] {
    let mut sa = [0u8; SOCKADDR_IN_LEN];
    sa[0] = SOCKADDR_IN_LEN as u8;
    sa[1] = 2;
    sa[2..4].copy_from_slice(&port.to_be_bytes());
    sa[4..8].copy_from_slice(&addr);
    sa
}

#[inline]
pub(super) fn socket(family: i64, kind: i64) -> Result<i32, Errno> {
    let fd = decode(unsafe { syscall3(SYS_SOCKET, family, kind, 0) })? as i32;
    prepare(fd)
}

/// `accept` hands back a descriptor without the listener's flags, so
/// each one is set again.
#[inline]
pub(super) fn accept(fd: i32) -> Result<i32, Errno> {
    let raw = unsafe { syscall6(SYS_ACCEPT, fd as i64, 0, 0, 0, 0, 0) };
    prepare(decode(raw)? as i32)
}

/// The descriptor carries `SO_NOSIGPIPE`, so a plain write is quiet.
#[inline]
pub(super) fn send(fd: i32, buf: &[u8]) -> Result<usize, Errno> {
    unsafe { crate::write(fd, buf) }
}

/// Close-on-exec, non-blocking and `SO_NOSIGPIPE`; on failure `fd` is
/// closed.
#[inline]
fn prepare(fd: i32) -> Result<i32, Errno> {
    let set = decode(unsafe { syscall3(SYS_FCNTL, fd as i64, F_SETFD, FD_CLOEXEC) })
        .and_then(|_| crate::spawn::set_nonblocking(fd))
        .and_then(|_| set_int_option(fd, SOL_SOCKET, SO_NOSIGPIPE, 1));
    match set {
        Ok(()) => Ok(fd),
        Err(e) => {
            let _ = crate::close(fd);
            Err(e)
        }
    }
}
