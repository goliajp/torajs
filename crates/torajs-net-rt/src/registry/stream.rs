//! Byte streams: sockets whose input is not cut into HTTP messages but
//! handed on as it arrives (`net`'s sockets, and later a TLS record
//! layer on one connection). They take their own events queue and are
//! read while the stream waiter waits, so the `http` module's loop and
//! a stream loop never take each other's events.
//!
//! A stream's events: `Connected` once a connection it opened is up,
//! `Data` (what one read-until-`EAGAIN` brought), `End` (the peer ended
//! its writing side; the stream still writes), `Drained` (every write
//! the socket did not take at once is now with the kernel), `Finished`
//! (its own FIN went), `Closed` (both sides ended and the socket
//! closed) and `Failed`. The program
//! ends its writing side with [`Registry::stream_end`] (a FIN once
//! what is queued is written) and drops a stream at once, with what is
//! queued, with [`Registry::stream_destroy`].

use std::collections::VecDeque;

use torajs_syscall::net::{self, Connect, Name, Shutdown};
use torajs_syscall::spawn::EAGAIN;
use torajs_syscall::{Errno, close};

use super::slab::slot_of;
use super::{EINTR, Event, Handle, Kind, Registry};
use crate::inbound::Side;
use crate::stats;

/// What a byte stream's handle holds beside the socket.
#[derive(Debug, Default)]
pub(super) struct Stream {
    /// The program ended its writing side: the FIN goes once the
    /// output is written.
    end_asked: bool,
    /// The FIN went.
    shut: bool,
    /// The peer's FIN arrived: nothing more is read.
    pub(super) peer_ended: bool,
    /// The bytes the socket has taken since it opened, which the
    /// program's write callbacks are measured against.
    pub(super) taken: u64,
}

/// The most one wake reads off a stream before it lets the others
/// have their turn.
const READ_MAX: usize = 256 * 1024;

impl Registry {
    /// The events queue of a handle: the streams' or the module's.
    pub(super) fn queue(&mut self, stream: bool) -> &mut VecDeque<Event> {
        if stream {
            &mut self.stream_ready
        } else {
            &mut self.ready
        }
    }

    /// Queue an event of the handle at `at` where its loop takes it.
    pub(super) fn push(&mut self, at: usize, event: Event) {
        let stream = self.handles[at].stream.is_some();
        self.queue(stream).push_back(event);
    }

    /// Whether a loop reads `h`: the stream loop a byte stream, the
    /// module (`waiting`) any other.
    pub(super) fn waits_on(&self, h: &Handle, waiting: bool) -> bool {
        if h.stream.is_some() {
            self.stream_waiting
        } else {
            waiting
        }
    }

    fn add_stream(&mut self, fd: i32, kind: Kind) -> u64 {
        let id = self.add(fd, kind, Side::Server);
        self.make_stream(slot_of(id));
        id
    }

    fn make_stream(&mut self, at: usize) {
        self.handles[at].stream = Some(Stream::default());
        self.handles.recount(at);
    }

    /// Listen for byte streams: the connections accepted are streams.
    pub fn stream_listen(&mut self, addr: [u8; 4], port: u16, backlog: i32) -> Result<u64, Errno> {
        let id = self.listen(addr, port, backlog)?;
        self.make_stream(slot_of(id));
        Ok(id)
    }

    /// Open a byte stream; `Connected` follows once it is up.
    pub fn stream_connect(&mut self, addr: [u8; 4], port: u16) -> Result<u64, Errno> {
        let fd = net::socket_tcp_v4()?;
        let started = net::connect_nonblock(fd, addr, port);
        stats::io(&started);
        let connecting = match started {
            Ok(Connect::Done) => false,
            Ok(Connect::InProgress) => true,
            Err(e) => {
                let _ = close(fd);
                return Err(e);
            }
        };
        let id = self.add_stream(fd, Kind::Opened { connecting });
        if !connecting {
            self.stream_ready.push_back(Event::Connected { id });
        }
        Ok(id)
    }

    /// An accepted connection of the listener at `at`: a stream when
    /// the listener is one.
    pub(super) fn add_accepted(&mut self, conn: i32, at: usize) -> u64 {
        let from = self.handles[at].id;
        let stream = self.handles[at].stream.is_some();
        let id = if stream {
            self.add_stream(conn, Kind::Accepted { from })
        } else {
            self.add(conn, Kind::Accepted { from }, Side::Server)
        };
        self.queue(stream)
            .push_back(Event::Accepted { conn: id, from });
        id
    }

    /// The IPv4 address and port of one end of the socket `id`.
    pub fn address(&self, id: u64, end: Name) -> Result<([u8; 4], u16), Errno> {
        let at = self.at(id).ok_or(Errno(9))?;
        net::address_v4(self.handles[at].fd, end)
    }

    /// End the stream's writing side once its output is written.
    /// False for a handle that is gone.
    pub fn stream_end(&mut self, id: u64) -> bool {
        let Some(at) = self.at(id) else {
            return false;
        };
        if let Some(s) = &mut self.handles[at].stream {
            s.end_asked = true;
        }
        self.flushed(at);
        self.reap();
        true
    }

    /// Drop the stream now, with whatever output is still queued; it
    /// produces no more events.
    pub fn stream_destroy(&mut self, id: u64) {
        if let Some(at) = self.at(id) {
            let h = &mut self.handles[at];
            h.out.clear();
            h.closing = true;
            self.handles.recount(at);
        }
        self.reap();
    }

    /// After a write on the stream at `at`: send the FIN once all is
    /// written and the program asked for it; close once both sides
    /// have ended.
    pub(super) fn stream_flushed(&mut self, at: usize) {
        let h = &mut self.handles[at];
        let connecting = matches!(h.kind, Kind::Opened { connecting: true });
        let Some(s) = &mut h.stream else {
            return;
        };
        if s.end_asked && !s.shut && h.out.is_empty() && !connecting && !h.closing {
            // a failed shutdown (the peer reset first) is not reported:
            // the end completes and the next read reports the reset
            stats::io(&net::shutdown(h.fd, Shutdown::Write));
            s.shut = true;
            let (id, taken) = (h.id, s.taken);
            self.stream_ready.push_back(Event::Finished { id, taken });
        }
        self.stream_done(at);
    }

    /// A write on the stream at `at` failed: drop it and say so, even
    /// while nothing reads it (the peer reset a half-open stream).
    pub(super) fn write_failed(&mut self, at: usize, errno: i32) {
        let h = &mut self.handles[at];
        h.closing = true;
        h.out.clear();
        let id = h.id;
        self.stream_ready
            .push_back(Event::WriteFailed { id, errno });
    }

    /// Close the stream at `at` once both sides have ended.
    fn stream_done(&mut self, at: usize) {
        let h = &mut self.handles[at];
        let Some(s) = &h.stream else {
            return;
        };
        if s.shut && s.peer_ended && !h.closing {
            h.closing = true;
            let conn = h.id;
            self.stream_ready.push_back(Event::Closed { conn });
        }
    }

    /// Read what has arrived on the stream at `at`, up to `EAGAIN` (or
    /// [`READ_MAX`]), as one `Data` event; then `End` if the peer ended.
    pub(super) fn stream_read(&mut self, at: usize) {
        let mut chunk = [0u8; 16 * 1024];
        let mut got = Vec::new();
        let h = &mut self.handles[at];
        let ended = loop {
            let r = unsafe { torajs_syscall::read(h.fd, &mut chunk) };
            stats::io(&r);
            match r {
                Ok(0) => break Some(0),
                Ok(n) => {
                    got.extend_from_slice(&chunk[..n]);
                    if got.len() >= READ_MAX {
                        break None;
                    }
                }
                Err(Errno(EINTR)) => {}
                Err(Errno(EAGAIN)) => break None,
                Err(Errno(e)) => break Some(e),
            }
        };
        let id = h.id;
        if !got.is_empty() {
            self.stream_ready.push_back(Event::Data { id, bytes: got });
        }
        match ended {
            None => {}
            Some(0) => {
                // a hang-up seen again (POLLHUP while writing) ends nothing new
                let Some(s) = self.handles[at].stream.as_mut().filter(|s| !s.peer_ended) else {
                    return;
                };
                s.peer_ended = true;
                self.stream_ready.push_back(Event::End { id });
                self.stream_done(at);
            }
            Some(e) => self.fail(at, e),
        }
    }
}
