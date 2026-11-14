//! The open sockets and the events they produced, and the two halves
//! of a wait on them: arm (which descriptors, for what) and dispatch
//! (accept, connect, write and read whatever the wait found ready).
//! The wait itself is the host loop's one `poll`.
//!
//! A handle's id is never reused, so an id the module still holds after
//! the socket went names nothing rather than another socket.

use std::collections::VecDeque;

use torajs_http1::{Framing, Version, encode_chunk, encode_last_chunk};
use torajs_http1::{encode_request_head, encode_response_head};
use torajs_syscall::net::{self, Connect};
use torajs_syscall::spawn::{EAGAIN, POLLERR, POLLHUP, POLLIN, POLLNVAL, POLLOUT};
use torajs_syscall::{Errno, close};

use crate::inbound::{End, Inbound, Message, Side};

pub mod client;
mod io;
use client::{Client, Completions};
use io::{flush, linger, resting, wants};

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
    Accepted { from: u32 },
    /// A connection the program opened; `connecting` until the
    /// handshake ends.
    Opened { connecting: bool },
}

#[derive(Debug)]
struct Handle {
    id: u32,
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
}

/// What a socket did, in the order the module learns of it.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// The listener `from` accepted a connection.
    Accepted { conn: u32, from: u32 },
    /// A whole request on an accepted connection.
    Request { conn: u32, from: u32, msg: Message },
    /// A whole response on an opened connection.
    Response { conn: u32, msg: Message },
    /// Output that reached [`HIGH_WATER`] is all written.
    Drained { id: u32 },
    /// The peer ended an accepted connection; its handle is gone.
    Closed { conn: u32 },
    /// A socket failed (an opened connection refused, reset, or ended
    /// before its response was whole); its handle is gone. `errno` 0 is
    /// a peer that hung up.
    Failed { id: u32, errno: i32 },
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
    handles: Vec<Handle>,
    next_id: u32,
    pub ready: VecDeque<Event>,
    /// The body of the event the module took last, until it copies it.
    pub body: Vec<u8>,
    /// The runtime's own requests still pending, by handle id: empty in
    /// a program that sends none, which then skips all their work.
    clients: Vec<(u32, Client)>,
    /// The outcomes of the runtime's own requests, for their sinks.
    done: Completions,
    /// The handles of the wait being armed, with their slots.
    armed: Vec<(u32, u32)>,
    /// The listeners resting through the wait being armed: they try
    /// again once it is over, and only they.
    rested: Vec<u32>,
}

impl Registry {
    #[cfg(test)]
    pub fn is_idle(&self) -> bool {
        self.handles.is_empty()
    }

    /// Rest a listener as a failed accept would.
    #[cfg(test)]
    pub fn stall(&mut self, id: u32) {
        let at = self.at(id).unwrap();
        self.handles[at].kind = Kind::Listener { stalled: true };
    }

    fn add(&mut self, fd: i32, kind: Kind, side: Side) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.handles.push(Handle {
            id,
            fd,
            kind,
            inbound: Inbound::new(side),
            out: Vec::new(),
            closing: false,
            drain: false,
            own: false,
        });
        id
    }

    fn at(&self, id: u32) -> Option<usize> {
        self.handles.iter().position(|h| h.id == id)
    }

    pub fn listen(&mut self, addr: [u8; 4], port: u16, backlog: i32) -> Result<u32, Errno> {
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

    pub fn connect(&mut self, addr: [u8; 4], port: u16) -> Result<u32, Errno> {
        let fd = net::socket_tcp_v4()?;
        let connecting = match net::connect_nonblock(fd, addr, port) {
            Ok(Connect::Done) => false,
            Ok(Connect::InProgress) => true,
            Err(e) => {
                let _ = close(fd);
                return Err(e);
            }
        };
        Ok(self.add(fd, Kind::Opened { connecting }, Side::Client(Vec::new())))
    }

    pub fn local_port(&mut self, id: u32) -> Result<u16, Errno> {
        let at = self.at(id).ok_or(Errno(9))?;
        net::getsockname_port(self.handles[at].fd)
    }

    /// Encode a head onto the handle's output: a response when `status`
    /// is not 0, else a request. `framing` < 0 is chunked (-1) or none.
    /// Answers the output the socket has not taken yet.
    pub fn head(
        &mut self,
        id: u32,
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
        }
        h.out.extend_from_slice(&buf);
        Ok(self.flushed(at))
    }

    /// Append body bytes: as they are, as one chunk, and/or the last
    /// chunk. Answers the output the socket has not taken yet, or
    /// `None` for a handle that is gone.
    pub fn send(&mut self, id: u32, data: &[u8], chunk: bool, last: bool) -> Option<usize> {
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
        Some(self.flushed(at))
    }

    /// Write what the socket takes now; mark a drain to report once
    /// the rest reaches [`HIGH_WATER`], and report it when all is out.
    fn flushed(&mut self, at: usize) -> usize {
        let h = &mut self.handles[at];
        flush(h);
        let left = h.out.len();
        if left >= HIGH_WATER {
            h.drain = true;
        } else if left == 0 && h.drain && !h.closing {
            h.drain = false;
            let id = h.id;
            self.emit(at, Event::Drained { id });
        }
        left
    }

    /// The program is done with the handle: it goes once its output is
    /// written.
    pub fn close(&mut self, id: u32) {
        if let Some(at) = self.at(id) {
            self.handles[at].closing = true;
        }
        self.reap();
    }

    /// Whether some socket has something to wait for: [`Registry::arm`]
    /// would add at least one descriptor, or answer a limit.
    pub fn has_wants(&self, waiting: bool) -> bool {
        (self.handles.iter()).any(|h| wants(h, waiting) != 0 || resting(h, waiting))
    }

    /// Hand every socket with something to wait for to `add` (its
    /// descriptor and `poll` events, answering a slot), without
    /// blocking. With `waiting` false only sockets with output left are
    /// armed: nothing reads what arrives until the module waits again.
    /// Answers how long the wait may last: [`STALL_MS`] while a
    /// listener rests, else no limit (-1).
    pub fn arm(&mut self, waiting: bool, mut add: impl FnMut(i32, i16) -> u32) -> i32 {
        self.armed.clear();
        self.rested.clear();
        for h in &self.handles {
            let events = wants(h, waiting);
            if events != 0 {
                self.armed.push((h.id, add(h.fd, events)));
            }
            if resting(h, waiting) {
                self.rested.push(h.id);
            }
        }
        let limit = if self.rested.is_empty() { -1 } else { STALL_MS };
        if self.clients.is_empty() {
            return limit;
        }
        self.client_limit(limit)
    }

    /// Act on what the wait saw, by the slots [`Registry::arm`] took:
    /// accept, finish connecting, write and read. Whole messages become
    /// events in [`Registry::ready`].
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
        for h in &mut self.handles {
            if let Kind::Listener { stalled } = &mut h.kind
                && self.rested.contains(&h.id)
            {
                *stalled = false;
            }
        }
        self.rested.clear();
        if !self.clients.is_empty() {
            self.expire();
        }
        self.reap();
    }

    fn ready_one(&mut self, id: u32, revents: i16) {
        let Some(at) = self.at(id) else {
            return;
        };
        if matches!(self.handles[at].kind, Kind::Listener { .. }) {
            return self.accept_all(at);
        }
        let h = &mut self.handles[at];
        if revents & (POLLOUT | POLLERR | POLLHUP) != 0
            && let Kind::Opened { connecting: true } = h.kind
        {
            if let Err(Errno(e)) = net::connect_result(h.fd) {
                return self.fail(at, e);
            }
            h.kind = Kind::Opened { connecting: false };
        }
        let reading = revents & (POLLIN | POLLERR | POLLHUP | POLLNVAL) != 0 && !h.closing;
        if !h.out.is_empty() {
            self.flushed(at);
        }
        if reading {
            self.read_all(at);
        }
    }

    /// Accept every pending connection. A connection that failed before
    /// it was accepted is skipped; any other error (out of descriptors
    /// or memory, most likely) rests the listener instead of spinning
    /// on it.
    fn accept_all(&mut self, at: usize) {
        let (fd, from) = (self.handles[at].fd, self.handles[at].id);
        loop {
            match net::accept_nonblock(fd) {
                Ok(Some(conn)) => {
                    let id = self.add(conn, Kind::Accepted { from }, Side::Server);
                    self.ready.push_back(Event::Accepted { conn: id, from });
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

    fn read_all(&mut self, at: usize) {
        let mut chunk = [0u8; 16 * 1024];
        let mut msgs = Vec::new();
        let h = &mut self.handles[at];
        let ended = loop {
            match unsafe { torajs_syscall::read(h.fd, &mut chunk) } {
                Ok(0) => break Some(0),
                Ok(n) => {
                    if h.inbound.feed(&chunk[..n], &mut msgs).is_err() {
                        break Some(-1);
                    }
                }
                Err(Errno(EAGAIN | EINTR)) => break None,
                Err(Errno(e)) => break Some(e),
            }
        };
        let (id, kind) = (h.id, &h.kind);
        let from = match *kind {
            Kind::Accepted { from } => Some(from),
            _ => None,
        };
        let answered = !msgs.is_empty();
        for msg in msgs {
            let event = match from {
                Some(from) => Event::Request {
                    conn: id,
                    from,
                    msg,
                },
                None => Event::Response { conn: id, msg },
            };
            self.emit(at, event);
        }
        if self.handles[at].own {
            self.headed(at);
        }
        match (ended, from) {
            (None, _) => {}
            // a request that is not HTTP is answered and the connection ended
            (Some(-1), Some(_)) => {
                let h = &mut self.handles[at];
                h.out
                    .extend_from_slice(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
                h.closing = true;
                flush(h);
                self.ready.push_back(Event::Closed { conn: id });
            }
            (Some(_), Some(_)) => {
                self.handles[at].closing = true;
                self.handles[at].out.clear();
                self.ready.push_back(Event::Closed { conn: id });
            }
            (Some(e), None) => match self.handles[at].inbound.end() {
                End::Last(msg) => {
                    self.handles[at].closing = true;
                    self.emit(at, Event::Response { conn: id, msg });
                }
                // a peer that ends before any response is a hang-up
                End::Clean if e == 0 && answered => self.handles[at].closing = true,
                _ => self.fail(at, e),
            },
        }
    }

    fn fail(&mut self, at: usize, errno: i32) {
        let h = &mut self.handles[at];
        h.closing = true;
        h.out.clear();
        let id = h.id;
        self.emit(at, Event::Failed { id, errno });
    }

    /// Drop every closing handle whose output is written. A connection
    /// ends its writing side first, so the peer reads everything
    /// before the end.
    fn reap(&mut self) {
        self.handles.retain(|h| {
            let gone = h.closing && h.out.is_empty();
            if gone {
                if !matches!(h.kind, Kind::Listener { .. }) {
                    linger(h.fd);
                }
                let _ = close(h.fd);
            }
            !gone
        });
    }
}
