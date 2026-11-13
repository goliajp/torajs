//! Requests the runtime itself sends (`fetch`), beside the module's
//! sockets: each opened connection carries one request, written whole,
//! and its outcome (the whole response, or why none came) goes to the
//! request's [`Sink`] instead of the module's events. A sink handle
//! reads whether or not the module waits, counts as alive while its
//! request is pending, and fails once its limits pass.
//!
//! The outcome is queued by the wait's dispatch and handed to the sink
//! by the source's ready job, so the sink runs between jobs and never
//! inside a dispatch; it may start the next request (a redirect). An
//! aborted request's socket closes at once and its sink is answered to
//! the caller, never called.
//!
//! The pending requests live beside the handles, so a program that
//! sends none (a server only) reads no clock and walks no list for them
//! in a wait; its handles carry one flag.

use std::collections::VecDeque;

use torajs_syscall::{Errno, close, monotonic_hz, monotonic_ticks};

use super::{Event, Kind, Registry};
use crate::inbound::Message;

/// Why a request got no response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The connection could not be made (its errno).
    Connect(i32),
    /// The connection failed or ended before the response was whole
    /// (its errno, 0 for a peer that hung up).
    Io(i32),
    /// The peer answered with something that is not HTTP.
    Protocol,
    /// A limit passed: the whole request's, or the handshake's.
    Timeout,
}

/// One request: `bytes`, a whole request whose method is `method`,
/// to `addr:port`. It fails once the monotonic clock reaches `by`, or
/// `connect_ms` into the handshake.
#[derive(Debug)]
pub struct Request<'a> {
    pub addr: [u8; 4],
    pub port: u16,
    pub method: &'a str,
    pub bytes: Vec<u8>,
    pub by: u64,
    pub connect_ms: u64,
}

/// What a request ended with.
pub type Outcome = Result<Message, Failure>;

/// Where a request's outcome goes, once.
pub type Sink = Box<dyn FnOnce(Outcome)>;

/// A pending request's sink and limits, in monotonic ticks: the whole
/// request, and the handshake.
pub(super) struct Client {
    sink: Sink,
    by: u64,
    connect_by: u64,
}

impl core::fmt::Debug for Client {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Client").field("by", &self.by).finish()
    }
}

/// The outcomes the wait found, oldest first, each with its handle's
/// id.
#[derive(Default)]
pub struct Completions(VecDeque<(u32, Sink, Outcome)>);

impl core::fmt::Debug for Completions {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.0.iter().map(|c| c.0)).finish()
    }
}

/// `ms` milliseconds in monotonic ticks.
fn ticks_of(ms: u64) -> u64 {
    ms.saturating_mul(monotonic_hz()) / 1000
}

impl Registry {
    /// Open the connection `req` asks for and write its bytes; its
    /// outcome goes to `sink`, also when the connection cannot even
    /// begin. Answers the request's id.
    pub fn request(&mut self, req: Request<'_>, sink: Sink) -> u32 {
        let id = match self.connect(req.addr, req.port) {
            Ok(id) => id,
            Err(Errno(e)) => {
                let id = self.next_id;
                self.next_id += 1;
                self.done.0.push_back((id, sink, Err(Failure::Connect(e))));
                return id;
            }
        };
        let at = self.handles.len() - 1;
        let handshake = monotonic_ticks().saturating_add(ticks_of(req.connect_ms));
        let h = &mut self.handles[at];
        h.inbound.expect_response(req.method);
        h.out = req.bytes;
        h.own = true;
        self.clients.push((
            id,
            Client {
                sink,
                by: req.by,
                connect_by: req.by.min(handshake),
            },
        ));
        self.flushed(at);
        id
    }

    /// Take the sink of the pending request on `id`.
    fn take_client(&mut self, id: u32) -> Option<Sink> {
        let i = self.clients.iter().position(|c| c.0 == id)?;
        Some(self.clients.swap_remove(i).1.sink)
    }

    /// Cancel the request on `id`: its socket closes at once and its
    /// sink comes back uncalled, also when its outcome is queued
    /// already. `None` when `id` names no pending request.
    pub fn abort(&mut self, id: u32) -> Option<Sink> {
        if let Some(sink) = self.take_client(id) {
            if let Some(at) = self.at(id) {
                let _ = close(self.handles.remove(at).fd);
            }
            return Some(sink);
        }
        let i = self.done.0.iter().position(|c| c.0 == id)?;
        self.done.0.remove(i).map(|c| c.1)
    }

    /// The oldest outcome the wait found, with its sink.
    pub fn completed(&mut self) -> Option<(Sink, Outcome)> {
        self.done
            .0
            .pop_front()
            .map(|(_, sink, outcome)| (sink, outcome))
    }

    /// Hand `event` of the handle at `at` on: to the module's events,
    /// or, for the runtime's own request, as its outcome (a response or
    /// a failure; anything else, and anything after the outcome, is
    /// dropped).
    pub(super) fn emit(&mut self, at: usize, event: Event) {
        if !self.handles[at].own {
            return self.ready.push_back(event);
        }
        let h = &self.handles[at];
        let outcome = match event {
            Event::Response { msg, .. } => Ok(msg),
            Event::Failed { errno, .. } => Err(match h.kind {
                Kind::Opened { connecting: true } => Failure::Connect(errno),
                _ if errno == -1 => Failure::Protocol,
                _ => Failure::Io(errno),
            }),
            _ => return,
        };
        let id = h.id;
        if let Some(sink) = self.take_client(id) {
            let h = &mut self.handles[at];
            h.closing = true;
            h.out.clear();
            self.done.0.push_back((id, sink, outcome));
        }
    }

    /// The wait's limit, `limit` (-1: none) lowered to the nearest
    /// limit of a pending request, rounded up to a whole millisecond.
    pub(super) fn client_limit(&self, limit: i32) -> i32 {
        let now = monotonic_ticks();
        let hz = monotonic_hz();
        let mut out = limit;
        for (id, c) in &self.clients {
            let by = self.client_by(*id, c);
            let ms = by.saturating_sub(now).saturating_mul(1000).div_ceil(hz);
            let ms = ms.min(i32::MAX as u64) as i32;
            if out < 0 || ms < out {
                out = ms;
            }
        }
        out
    }

    /// Fail every pending request whose limit has passed.
    pub(super) fn expire(&mut self) {
        let now = monotonic_ticks();
        let mut i = 0;
        while i < self.clients.len() {
            let (id, c) = &self.clients[i];
            if now < self.client_by(*id, c) {
                i += 1;
                continue;
            }
            let (id, c) = self.clients.swap_remove(i);
            if let Some(at) = self.at(id) {
                let h = &mut self.handles[at];
                h.closing = true;
                h.out.clear();
            }
            self.done.0.push_back((id, c.sink, Err(Failure::Timeout)));
        }
    }

    /// The limit the request on `id` waits against now: the
    /// handshake's while it lasts, else the whole request's.
    fn client_by(&self, id: u32, c: &Client) -> u64 {
        let connecting = (self.at(id))
            .is_some_and(|at| matches!(self.handles[at].kind, Kind::Opened { connecting: true }));
        if connecting { c.connect_by } else { c.by }
    }
}
