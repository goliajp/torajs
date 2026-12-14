//! The Linux half of [`super`]. Constants and the `sockaddr_in`
//! layout are `asm-generic/socket.h`, `linux/in.h` and
//! `asm-generic/errno.h`, which arm64 and x86_64 share.

use super::SOCKADDR_IN_LEN;
use crate::Errno;
use crate::arch::syscall6;
use crate::safe::decode;
use crate::sysno::*;

pub(super) const EINPROGRESS: i32 = 115;
pub(super) const EADDRINUSE: i32 = 98;
pub(super) const EADDRNOTAVAIL: i32 = 99;
pub(super) const ECONNRESET: i32 = 104;
pub(super) const ECONNREFUSED: i32 = 111;
pub(super) const ECONNABORTED: i32 = 103;
pub(super) const EPROTO: i32 = 71;
pub(super) const ENETDOWN: i32 = 100;
pub(super) const ENETUNREACH: i32 = 101;
pub(super) const ENOTCONN: i32 = 107;
pub(super) const ETIMEDOUT: i32 = 110;
pub(super) const EHOSTUNREACH: i32 = 113;

pub(super) const SOL_SOCKET: i64 = 1;
pub(super) const SO_REUSEADDR: i64 = 2;
pub(super) const SO_ERROR: i64 = 4;

const SOCK_NONBLOCK: i64 = 0o4000;
const SOCK_CLOEXEC: i64 = 0o2000000;
const MSG_NOSIGNAL: i64 = 0x4000;

/// `sin_family` (a native-order `u16`), `sin_port` in network order,
/// `sin_addr`, eight bytes of zero.
#[inline]
pub(super) fn sockaddr_in(addr: [u8; 4], port: u16) -> [u8; SOCKADDR_IN_LEN] {
    let mut sa = [0u8; SOCKADDR_IN_LEN];
    sa[0..2].copy_from_slice(&2u16.to_ne_bytes());
    sa[2..4].copy_from_slice(&port.to_be_bytes());
    sa[4..8].copy_from_slice(&addr);
    sa
}

#[inline]
pub(super) fn socket(family: i64, kind: i64) -> Result<i32, Errno> {
    let kind = kind | SOCK_NONBLOCK | SOCK_CLOEXEC;
    let raw = unsafe { syscall6(SYS_SOCKET, family, kind, 0, 0, 0, 0) };
    decode(raw).map(|fd| fd as i32)
}

#[inline]
pub(super) fn accept(fd: i32) -> Result<i32, Errno> {
    let flags = SOCK_NONBLOCK | SOCK_CLOEXEC;
    let raw = unsafe { syscall6(SYS_ACCEPT4, fd as i64, 0, 0, flags, 0, 0) };
    decode(raw).map(|fd| fd as i32)
}

/// No per-descriptor switch for `SIGPIPE` here: each write asks for
/// `MSG_NOSIGNAL`.
#[inline]
pub(super) fn send(fd: i32, buf: &[u8]) -> Result<usize, Errno> {
    let raw = unsafe {
        syscall6(
            SYS_SENDTO,
            fd as i64,
            buf.as_ptr() as i64,
            buf.len() as i64,
            MSG_NOSIGNAL,
            0,
            0,
        )
    };
    decode(raw).map(|n| n as usize)
}
