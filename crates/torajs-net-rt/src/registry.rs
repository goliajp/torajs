//! The open sockets and the events they produced, and the two halves
//! of a wait on them: arm (the wait's limit) and dispatch (what the
//! wait left to do). Every socket works through the loop's completion
//! queue (`queue`): a listener's accepts, a connection's reads, the end
//! of a handshake and room to write after a full socket all arrive in
//! callbacks while dispatch turns the queue. The wait itself is the
//! host loop's one `poll`, which only the queue's own descriptors join.
//!
//! A handle's id names it alone: once the socket went, an id the module
//! still holds names nothing rather than another socket (see `slab`).

use std::collections::VecDeque;

use torajs_http1::{Framing, Version, encode_chunk, encode_last_chunk};
use torajs_http1::{encode_request_head, encode_response_head};
use torajs_ioq::Completion;
use torajs_syscall::net::{self, Connect};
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
use io::{flush, resting};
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
    /// Its read (a listener's accept) on the completion queue,
    /// registered once it is connected (listening).
    rx: Completion,
    /// Its wait for room to write, or for the handshake to end, set up
    /// while output is left.
    tx: Completion,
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
    /// The listeners resting through the wait being made: they try
    /// again once it is over, and only they.
    rested: Vec<u64>,
    /// The listeners resting since an accept failed, by id.
    stalled: Vec<u64>,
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
        let h = &mut self.handles[at];
        h.kind = Kind::Listener { stalled: true };
        unsafe { (*queue::io()).pause(&mut h.rx) };
        self.stalled.push(id);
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
        let id = self.add(fd, Kind::Listener { stalled: false }, Side::Server);
        let h = &mut self.handles[slab::slot_of(id)];
        unsafe { (*queue::io()).accept(&mut h.rx, h.fd) };
        Ok(id)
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
        let at = slab::slot_of(id);
        if connecting {
            let h = &mut self.handles[at];
            unsafe { (*queue::io()).writable(&mut h.tx, h.fd) };
        } else {
            self.watch(at);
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
        // the rest goes once the queue reports room; a wait already in
        // progress is left as it is
        let h = &mut self.handles[at];
        if left > 0 && !matches!(h.kind, Kind::Opened { connecting: true }) {
            unsafe { (*queue::io()).writable(&mut h.tx, h.fd) };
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
    /// would answer a limit, or a completion is due.
    pub fn has_wants(&self, waiting: bool) -> bool {
        let alive = self.handles.alive(waiting, self.stream_waiting);
        debug_assert_eq!(alive, self.scan_wants(waiting));
        alive
    }

    /// Hand the completion queue's own descriptors to `add` (each with
    /// its `poll` events), without blocking: every socket waits through
    /// the queue. Answers how long the wait may last: 0 while the queue
    /// has work left over, [`STALL_MS`] while a listener the module
    /// waits on rests, else no limit (-1).
    pub fn arm(&mut self, waiting: bool, mut add: impl FnMut(i32, i16) -> u32) -> i32 {
        self.rested.clear();
        #[cfg(test)]
        for waiting in [false, true] {
            assert_eq!(self.has_wants(waiting), self.scan_wants(waiting));
        }
        // a listener closed while it rested is gone
        let mut stalled = core::mem::take(&mut self.stalled);
        stalled.retain(|&id| self.at(id).is_some());
        for &id in &stalled {
            let h = &self.handles[slab::slot_of(id)];
            if resting(h, self.waits_on(h, waiting)) {
                self.rested.push(id);
            }
        }
        self.stalled = stalled;
        let io = queue::io();
        if unsafe { (*io).submit() }.is_err() {
            queue::fatal()
        }
        let backlog = unsafe { (*io).has_backlog() };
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

    /// What is left after the completion queue's turn, whose callbacks
    /// made the events in [`Registry::ready`]: listeners that rested
    /// through this wait take their waiting connections again (one that
    /// stalled during it rests through the next), deadlines pass, and
    /// closed handles go.
    pub fn dispatch(&mut self) {
        for id in core::mem::take(&mut self.rested) {
            let Some(at) = self.at(id) else {
                continue;
            };
            let h = &mut self.handles[at];
            if let Kind::Listener { stalled } = &mut h.kind {
                *stalled = false;
                unsafe { (*queue::io()).resume(&mut h.rx) };
                self.stalled.retain(|&s| s != id);
            }
        }
        if !self.clients.is_empty() {
            self.expire();
        }
        self.reap();
    }

    pub(super) fn fail(&mut self, at: usize, errno: i32) {
        let h = &mut self.handles[at];
        h.closing = true;
        h.out.clear();
        let id = h.id;
        self.emit(at, Event::Failed { id, errno });
    }
}
