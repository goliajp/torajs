//! The open sockets and the events they produced, and the two halves
//! of a wait on them: arm (which descriptors, for what) and dispatch
//! (accept, connect and write whatever the wait found ready). A
//! connection reads through the loop's completion queue (`queue`): its
//! bytes arrive in a callback while dispatch turns the queue. The wait
//! itself is the host loop's one `poll`, which the queue's own
//! descriptor joins.
//!
//! A handle's id names it alone: once the socket went, an id the module
//! still holds names nothing rather than another socket (see `slab`).

use std::collections::VecDeque;

use torajs_http1::{Framing, Version, encode_chunk, encode_last_chunk};
use torajs_http1::{encode_request_head, encode_response_head};
use torajs_ioq::Completion;
use torajs_syscall::net::{self, Connect};
use torajs_syscall::spawn::{POLLERR, POLLHUP, POLLOUT};
use torajs_syscall::{Errno, close};

use crate::inbound::{Inbound, Message, Side};
use crate::stats;

pub mod client;
mod io;
mod queue;
mod read;
mod slab;
mod stream;
use client::{Client, Completions};
use io::{flush, polled, resting};
#[cfg(test)]
pub(crate) use queue::turn_for as queue_turn_for;
pub(crate) use queue::turn_now as queue_turn;
use slab::Slab;
use stream::Stream;

const EINTR: i32 = 4;

/// Output a socket has not taken, at or past which a write answers
/// "wait for drain" and the handle reports once all of it is written.
pub const HIGH_WATER: usize = 16 * 1024;

/// How long a listener that could not accept (out of descriptors, say)
/// rests before it tries again, in milliseconds: retrying at once would
/// spin, as the pending connection keeps it readable.
const STALL_MS: i32 = 100;

#[derive(Debug)]
enum Kind {
    /// `stalled` after an accept failed.
    Listener { stalled: bool },
    /// A connection the listener `from` accepted.
    Accepted { from: u64 },
    /// A connection the program opened; `connecting` until the
    /// handshake ends.
    Opened { connecting: bool },
}

#[derive(Debug)]
struct Handle {
    id: u64,
    fd: i32,
    kind: Kind,
    inbound: Inbound,
    /// Bytes written but not yet taken by the socket.
    out: Vec<u8>,
    /// The program closed it: it goes once `out` is written, and
    /// produces no events.
    closing: bool,
    /// `out` reached [`HIGH_WATER`]: report when it is all written.
    drain: bool,
    /// A request the runtime sent itself: it reads whether or not the
    /// module waits, and its outcome is not an event.
    own: bool,
    /// A byte stream: its input is handed on as it arrives.
    stream: Option<Stream>,
    /// What the handle counts toward in the slab, as last counted.
    counted: u8,
    /// Its read on the completion queue, registered once it is
    /// connected.
    rx: Completion,
    /// An opened HTTP connection handed on a response to the request
    /// it sent last: the peer may end it without that being a failure.
    answered: bool,
}

/// What a socket did, in the order the module learns of it.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// The listener `from` accepted a connection.
    Accepted { conn: u64, from: u64 },
    /// A whole request on an accepted connection.
    Request { conn: u64, from: u64, msg: Message },
    /// A whole response on an opened connection.
    Response { conn: u64, msg: Message },
    /// Output that reached [`HIGH_WATER`] is all written; `taken`, a
    /// byte stream's bytes written since it opened (0 for others).
    Drained { id: u64, taken: u64 },
    /// The peer ended an accepted connection; its handle is gone.
    Closed { conn: u64 },
    /// A socket failed (an opened connection refused, reset, or ended
    /// before its response was whole); its handle is gone. `errno` 0 is
    /// a peer that hung up.
    Failed { id: u64, errno: i32 },
    /// A byte stream opened by the program is up.
    Connected { id: u64 },
    /// Bytes arrived on a byte stream.
    Data { id: u64, bytes: Vec<u8> },
    /// The peer ended its side of a byte stream, which still writes.
    End { id: u64 },
    /// A byte stream's FIN went: all it was given (`taken` bytes) is
    /// with the kernel.
    Finished { id: u64, taken: u64 },
    /// A write on a byte stream failed (`EPIPE`, `ECONNRESET`); its
    /// handle is gone.
    WriteFailed { id: u64, errno: i32 },
}

/// Why a head was not queued.
#[derive(Debug, PartialEq, Eq)]
pub enum HeadError {
    /// The handle is gone: its peer hung up, or it failed.
    Gone,
    /// HTTP cannot carry the head (a byte a field may not hold).
    Refused,
}

#[derive(Debug, Default)]
pub struct Registry {
    handles: Slab,
    /// The last id given to a request that failed before it had a
    /// socket.
    socketless: u64,
    pub ready: VecDeque<Event>,
    /// The body of the event the module took last, until it copies it.
    pub body: Vec<u8>,
    /// The runtime's own requests still pending, by handle id: empty in
    /// a program that sends none, which then skips all their work.
    clients: Vec<(u64, Client)>,
    /// The outcomes of the runtime's own requests, for their sinks.
    done: Completions,
    /// The byte streams' events, apart from the module's.
    pub stream_ready: VecDeque<Event>,
    /// Whether a loop waits on the byte streams' events.
    pub stream_waiting: bool,
    /// The handles of the wait being armed, with their slots.
    armed: Vec<(u64, u32)>,
    /// The listeners resting through the wait being armed: they try
    /// again once it is over, and only they.
    rested: Vec<u64>,
}

impl Registry {
    #[cfg(test)]
    pub fn is_idle(&self) -> bool {
        self.handles.is_empty()
    }

    /// Rest a listener as a failed accept would.
    #[cfg(test)]
    pub fn stall(&mut self, id: u64) {
        let at = self.at(id).unwrap();
        self.handles[at].kind = Kind::Listener { stalled: true };
    }

    pub fn listen(&mut self, addr: [u8; 4], port: u16, backlog: i32) -> Result<u64, Errno> {
        let fd = net::socket_tcp_v4()?;
        let bound = net::set_reuseaddr(fd)
            .and_then(|()| net::bind_v4(fd, addr, port))
            .and_then(|()| net::listen(fd, backlog));
        if let Err(e) = bound {
            let _ = close(fd);
            return Err(e);
        }
        Ok(self.add(fd, Kind::Listener { stalled: false }, Side::Server))
    }

    pub fn connect(&mut self, addr: [u8; 4], port: u16) -> Result<u64, Errno> {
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
        let id = self.add(fd, Kind::Opened { connecting }, Side::Client(Vec::new()));
        if !connecting {
            self.watch(slab::slot_of(id));
        }
        Ok(id)
    }

    pub fn local_port(&mut self, id: u64) -> Result<u16, Errno> {
        let at = self.at(id).ok_or(Errno(9))?;
        net::getsockname_port(self.handles[at].fd)
    }

    /// Encode a head onto the handle's output: a response when `status`
    /// is not 0, else a request. `framing` < 0 is chunked (-1) or none.
    /// Answers the output the socket has not taken yet.
    pub fn head(
        &mut self,
        id: u64,
        status: u16,
        a: &str,
        b: &str,
        fields: &[(&[u8], &[u8])],
        framing: f64,
    ) -> Result<usize, HeadError> {
        let at = self.at(id).ok_or(HeadError::Gone)?;
        let h = &mut self.handles[at];
        let framing = if framing == -1.0 {
            Framing::Chunked
        } else if framing < 0.0 {
            Framing::Unframed
        } else {
            Framing::Length(framing as u64)
        };
        // field names are tokens, so ASCII; a name that is not is refused below
        let names: Vec<&str> = fields
            .iter()
            .map(|(n, _)| core::str::from_utf8(n).unwrap_or("\u{0}"))
            .collect();
        let fields: Vec<(&str, &[u8])> = names.iter().zip(fields).map(|(n, f)| (*n, f.1)).collect();
        let mut buf = Vec::new();
        let encoded = if status != 0 {
            encode_response_head(&mut buf, Version::Http11, status, a, &fields, framing)
        } else {
            encode_request_head(&mut buf, a, b, Version::Http11, &fields, framing)
        };
        if encoded.is_err() {
            return Err(HeadError::Refused);
        }
        if status == 0 {
            h.inbound.expect_response(a);
            h.answered = false;
        }
        h.out.extend_from_slice(&buf);
        Ok(self.flushed(at))
    }

    /// Append body bytes: as they are, as one chunk, and/or the last
    /// chunk. Answers the output the socket has not taken yet, or
    /// `None` for a handle that is gone.
    pub fn send(&mut self, id: u64, data: &[u8], chunk: bool, last: bool) -> Option<usize> {
        let at = self.at(id)?;
        let h = &mut self.handles[at];
        if chunk {
            encode_chunk(&mut h.out, data);
        } else {
            h.out.extend_from_slice(data);
        }
        if last {
            encode_last_chunk(&mut h.out);
        }
        let left = self.flushed(at);
        // a stream whose write failed is gone
        let h = &self.handles[at];
        (!(h.closing && h.stream.is_some())).then_some(left)
    }

    /// Write what the socket takes now; mark a drain to report once
    /// the rest reaches [`HIGH_WATER`], and report it when all is out.
    fn flushed(&mut self, at: usize) -> usize {
        let h = &mut self.handles[at];
        if let Err(e) = flush(h)
            && h.stream.is_some()
        {
            self.write_failed(at, e);
            self.handles.recount(at);
            return 0;
        }
        let left = h.out.len();
        // a stream reports every write the socket did not take at once,
        // as its callbacks wait for the bytes to reach the kernel
        if left >= HIGH_WATER || (left > 0 && h.stream.is_some()) {
            h.drain = true;
        } else if left == 0 && h.drain && !h.closing {
            h.drain = false;
            let (id, taken) = (h.id, h.stream.as_ref().map_or(0, |s| s.taken));
            self.emit(at, Event::Drained { id, taken });
        }
        if self.handles[at].stream.is_some() {
            self.stream_flushed(at);
        }
        self.handles.recount(at);
        left
    }

    /// The program is done with the handle: it goes once its output is
    /// written.
    pub fn close(&mut self, id: u64) {
        if let Some(at) = self.at(id) {
            self.handles[at].closing = true;
            self.handles.recount(at);
        }
        self.reap();
    }

    /// Whether some socket has something to wait for: [`Registry::arm`]
    /// would add at least one descriptor, or answer a limit.
    pub fn has_wants(&self, waiting: bool) -> bool {
        let alive = self.handles.alive(waiting, self.stream_waiting);
        debug_assert_eq!(alive, self.scan_wants(waiting));
        alive
    }

    /// Hand every socket with something to wait for to `add` (its
    /// descriptor and `poll` events, answering a slot), without
    /// blocking: a listener while the module waits, and a socket with
    /// output left or a handshake to end. A connection's input comes
    /// through the completion queue, whose own descriptors join the
    /// wait. Answers how long the wait may last: 0 while the queue has
    /// reads left over, [`STALL_MS`] while a listener rests, else no
    /// limit (-1).
    pub fn arm(&mut self, waiting: bool, mut add: impl FnMut(i32, i16) -> u32) -> i32 {
        self.armed.clear();
        self.rested.clear();
        #[cfg(test)]
        for waiting in [false, true] {
            assert_eq!(self.has_wants(waiting), self.scan_wants(waiting));
        }
        for h in self.handles.iter() {
            let waiting = self.waits_on(h, waiting);
            let events = polled(h, waiting);
            if events != 0 {
                self.armed.push((h.id, add(h.fd, events)));
            }
            if resting(h, waiting) {
                self.rested.push(h.id);
            }
        }
        let io = queue::io();
        if unsafe { (*io).submit() }.is_err() {
            queue::fatal()
        }
        let backlog = unsafe { (*io).has_backlog() };
        // the queue's descriptors are turned in dispatch, not answered by slot
        if !backlog {
            unsafe {
                (*io).poll_fds(|fd, ev| {
                    add(fd, ev);
                })
            }
        }
        let limit = if backlog {
            0
        } else if self.rested.is_empty() {
            -1
        } else {
            STALL_MS
        };
        if self.clients.is_empty() {
            return limit;
        }
        self.client_limit(limit)
    }

    /// Act on what the wait saw, by the slots [`Registry::arm`] took:
    /// accept, finish connecting and write. Whole messages, which the
    /// completion queue's turn before it brought, are events in
    /// [`Registry::ready`].
    pub fn dispatch(&mut self, revents: impl Fn(u32) -> i16) {
        let armed = core::mem::take(&mut self.armed);
        for &(id, slot) in &armed {
            let r = revents(slot);
            if r != 0 {
                self.ready_one(id, r);
            }
        }
        self.armed = armed;
        self.armed.clear();
        // a listener that rested through this wait tries again; one
        // that stalled during it rests through the next
        for id in core::mem::take(&mut self.rested) {
            if let Some(at) = self.at(id)
                && let Kind::Listener { stalled } = &mut self.handles[at].kind
            {
                *stalled = false;
            }
        }
        if !self.clients.is_empty() {
            self.expire();
        }
        self.reap();
    }

    fn ready_one(&mut self, id: u64, revents: i16) {
        let Some(at) = self.at(id) else {
            return;
        };
        self.ready_at(at, revents);
        self.handles.recount(at);
    }

    fn ready_at(&mut self, at: usize, revents: i16) {
        if matches!(self.handles[at].kind, Kind::Listener { .. }) {
            return self.accept_all(at);
        }
        let h = &mut self.handles[at];
        if revents & (POLLOUT | POLLERR | POLLHUP) != 0
            && let Kind::Opened { connecting: true } = h.kind
        {
            let done = net::connect_result(h.fd);
            stats::io(&done);
            if let Err(Errno(e)) = done {
                return self.fail(at, e);
            }
            h.kind = Kind::Opened { connecting: false };
            if h.stream.is_some() {
                self.stream_ready.push_back(Event::Connected { id: h.id });
            }
            self.watch(at);
        }
        let h = &self.handles[at];
        if !h.out.is_empty() || h.stream.is_some() {
            self.flushed(at);
        }
    }

    /// Accept every pending connection. A connection that failed before
    /// it was accepted is skipped; any other error (out of descriptors
    /// or memory, most likely) rests the listener instead of spinning
    /// on it.
    fn accept_all(&mut self, at: usize) {
        let fd = self.handles[at].fd;
        loop {
            let got = net::accept_nonblock(fd);
            stats::accept(&got);
            match got {
                Ok(Some(conn)) => {
                    self.add_accepted(conn, at);
                }
                Ok(None) => return,
                Err(Errno(EINTR | net::ECONNABORTED | net::EPROTO)) => {}
                Err(_) => {
                    self.handles[at].kind = Kind::Listener { stalled: true };
                    return;
                }
            }
        }
    }

    pub(super) fn fail(&mut self, at: usize, errno: i32) {
        let h = &mut self.handles[at];
        h.closing = true;
        h.out.clear();
        let id = h.id;
        self.emit(at, Event::Failed { id, errno });
    }
}
