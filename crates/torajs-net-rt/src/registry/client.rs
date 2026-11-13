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

/// A sink handle's request.
pub(super) struct Client {
    /// Taken when the outcome is queued.
    sink: Option<Sink>,
    /// The limits, in monotonic ticks: the whole request, and the
    /// handshake.
    by: u64,
    connect_by: u64,
}

impl core::fmt::Debug for Client {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Client")
            .field("pending", &self.sink.is_some())
            .field("by", &self.by)
            .finish()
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
        h.client = Some(Client {
            sink: Some(sink),
            by: req.by,
            connect_by: req.by.min(handshake),
        });
        self.flushed(at);
        id
    }

    /// Cancel the request on `id`: its socket closes at once and its
    /// sink comes back uncalled, also when its outcome is queued
    /// already. `None` when `id` names no pending request.
    pub fn abort(&mut self, id: u32) -> Option<Sink> {
        let mut sink = None;
        if let Some(at) = self.at(id)
            && self.handles[at].client.is_some()
        {
            let h = self.handles.remove(at);
            let _ = close(h.fd);
            sink = h.client.and_then(|c| c.sink);
        }
        if sink.is_none()
            && let Some(i) = self.done.0.iter().position(|c| c.0 == id)
        {
            sink = self.done.0.remove(i).map(|c| c.1);
        }
        sink
    }

    /// The oldest outcome the wait found, with its sink.
    pub fn completed(&mut self) -> Option<(Sink, Outcome)> {
        self.done
            .0
            .pop_front()
            .map(|(_, sink, outcome)| (sink, outcome))
    }

    /// Hand `event` of the handle at `at` on: to the module's events,
    /// or, for a sink handle, as its outcome (a response or a failure;
    /// anything else, and anything after the outcome, is dropped).
    pub(super) fn emit(&mut self, at: usize, event: Event) {
        let h = &mut self.handles[at];
        let Some(client) = &mut h.client else {
            return self.ready.push_back(event);
        };
        let outcome = match event {
            Event::Response { msg, .. } => Ok(msg),
            Event::Failed { errno, .. } => Err(match h.kind {
                Kind::Opened { connecting: true } => Failure::Connect(errno),
                _ if errno == -1 => Failure::Protocol,
                _ => Failure::Io(errno),
            }),
            _ => return,
        };
        if let Some(sink) = client.sink.take() {
            h.closing = true;
            h.out.clear();
            self.done.0.push_back((h.id, sink, outcome));
        }
    }

    /// The wait's limit, `limit` (-1: none) lowered to the nearest
    /// limit of a pending request, rounded up to a whole millisecond.
    pub(super) fn client_limit(&self, limit: i32) -> i32 {
        let now = monotonic_ticks();
        let hz = monotonic_hz();
        let mut out = limit;
        for h in &self.handles {
            let Some(Client { sink: Some(_), .. }) = &h.client else {
                continue;
            };
            let by = client_by(h);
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
        for at in 0..self.handles.len() {
            let h = &mut self.handles[at];
            let pending = matches!(&h.client, Some(Client { sink: Some(_), .. }));
            if pending && now >= client_by(h) {
                let sink = h.client.as_mut().and_then(|c| c.sink.take());
                h.closing = true;
                h.out.clear();
                if let Some(sink) = sink {
                    let id = h.id;
                    self.done.0.push_back((id, sink, Err(Failure::Timeout)));
                }
            }
        }
    }
}

/// The limit a sink handle waits against now: the handshake's while
/// it lasts, else the whole request's.
fn client_by(h: &super::Handle) -> u64 {
    match (&h.client, &h.kind) {
        (Some(c), Kind::Opened { connecting: true }) => c.connect_by,
        (Some(c), _) => c.by,
        (None, _) => u64::MAX,
    }
}
