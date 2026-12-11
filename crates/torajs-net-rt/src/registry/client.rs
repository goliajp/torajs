//! Requests the runtime itself sends (`fetch`), beside the module's
//! sockets: each opened connection carries one request, written whole,
//! and its outcome (the response, or why none came) goes to the
//! request's [`Sink`] instead of the module's events. A sink handle
//! reads whether or not the module waits, counts as alive while its
//! request is pending, and fails once its limits pass.
//!
//! A request sent `head_first` hands its response on as soon as the
//! head is whole ([`Arrival::Head`]); its body keeps arriving on the
//! open connection and goes, whole, to the [`BodySink`] the caller
//! attaches then ([`Registry::attach_body`]), or the failure that cut
//! it. A response whose body came with its head is [`Arrival::Whole`].
//!
//! Outcomes are queued by the wait (its callbacks and its settle) and
//! handed to their sinks by the source's ready job, so a sink runs
//! between jobs and never inside a wait; it may start the next request (a redirect). An
//! aborted request's socket closes at once and its sinks are answered
//! to the caller, never called.
//!
//! The pending requests live beside the handles, so a program that
//! sends none (a server only) reads no clock and walks no list for them
//! in a wait; its handles carry one flag.

use std::collections::VecDeque;

use torajs_syscall::{Errno, close, monotonic_hz, monotonic_ticks};

use super::slab::slot_of;
use super::{Event, Kind, Registry};
use crate::inbound::Message;

/// Why a request got no response, or its body was cut.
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
/// `connect_ms` into the handshake; `head_first` hands the response on
/// once its head is whole.
#[derive(Debug)]
pub struct Request<'a> {
    pub addr: [u8; 4],
    pub port: u16,
    pub method: &'a str,
    pub bytes: Vec<u8>,
    pub by: u64,
    pub connect_ms: u64,
    pub head_first: bool,
}

/// A response as it reaches the sink.
#[derive(Debug, PartialEq, Eq)]
pub enum Arrival {
    /// Head and body.
    Whole(Message),
    /// The head, its body still to come (to a [`BodySink`]).
    Head(Message),
}

/// What a request ended with.
pub type Outcome = Result<Arrival, Failure>;

/// Where a request's outcome goes, once.
pub type Sink = Box<dyn FnOnce(Outcome)>;

/// What the body of an [`Arrival::Head`] ended with.
pub type BodyOutcome = Result<Vec<u8>, Failure>;

/// Where such a body goes, once.
pub type BodySink = Box<dyn FnOnce(BodyOutcome)>;

/// Where a pending request is.
enum Stage {
    /// No response yet.
    Head(Sink),
    /// The head went on; the body arrives, for its sink once attached.
    Body(Option<BodySink>),
    /// The body ended before its sink was attached.
    Ended(BodyOutcome),
}

/// A pending request's stage and limits, in monotonic ticks: the whole
/// request, and the handshake.
pub(super) struct Client {
    stage: Stage,
    by: u64,
    connect_by: u64,
}

impl core::fmt::Debug for Client {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Client").field("by", &self.by).finish()
    }
}

/// An outcome the wait found, with the sink it goes to.
pub struct Job(Done);

enum Done {
    Head(Sink, Outcome),
    Body(BodySink, BodyOutcome),
}

impl Job {
    /// Hand the outcome to its sink.
    pub fn run(self) {
        match self.0 {
            Done::Head(sink, o) => sink(o),
            Done::Body(sink, o) => sink(o),
        }
    }
}

/// What an abort took from a request: its sinks, uncalled, for the
/// caller to drop once the registry is no longer borrowed.
pub struct Cancelled {
    _stage: Option<Stage>,
    _done: Vec<Done>,
}

/// The outcomes the wait found, oldest first, each with its handle's
/// id.
#[derive(Default)]
pub struct Completions(VecDeque<(u64, Done)>);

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
    pub fn request(&mut self, req: Request<'_>, sink: Sink) -> u64 {
        let id = match self.connect(req.addr, req.port) {
            Ok(id) => id,
            Err(Errno(e)) => {
                let id = self.socketless_id();
                let done = Done::Head(sink, Err(Failure::Connect(e)));
                self.done.0.push_back((id, done));
                return id;
            }
        };
        let at = slot_of(id);
        let handshake = monotonic_ticks().saturating_add(ticks_of(req.connect_ms));
        let h = &mut self.handles[at];
        h.inbound.expect_response(req.method);
        if req.head_first {
            h.inbound.announce_head();
        }
        h.out = req.bytes;
        h.own = true;
        self.clients.push((
            id,
            Client {
                stage: Stage::Head(sink),
                by: req.by,
                connect_by: req.by.min(handshake),
            },
        ));
        self.flushed(at);
        id
    }

    fn client_at(&self, id: u64) -> Option<usize> {
        self.clients.iter().position(|c| c.0 == id)
    }

    /// Send the body of the request on `id`, whose head went on as
    /// [`Arrival::Head`], to `sink`; `sink` comes back when `id` names
    /// no such request.
    pub fn attach_body(&mut self, id: u64, sink: BodySink) -> Option<BodySink> {
        let Some(i) = self.client_at(id) else {
            return Some(sink);
        };
        match &mut self.clients[i].1.stage {
            Stage::Body(slot @ None) => *slot = Some(sink),
            Stage::Ended(_) => {
                let Stage::Ended(o) = self.clients.swap_remove(i).1.stage else {
                    unreachable!("matched above")
                };
                self.done.0.push_back((id, Done::Body(sink, o)));
            }
            _ => return Some(sink),
        }
        None
    }

    /// Cancel the request on `id`: its socket closes at once and its
    /// sinks come back uncalled, also those whose outcome is queued
    /// already. `None` when `id` names no pending request.
    pub fn abort(&mut self, id: u64) -> Option<Cancelled> {
        let stage = self
            .client_at(id)
            .map(|i| self.clients.swap_remove(i).1.stage);
        if let Some(at) = self.at(id) {
            let h = &mut self.handles[at];
            unsafe {
                (*super::queue::io()).close(&mut h.rx);
                (*super::queue::io()).close(&mut h.tx);
            }
            let _ = close(h.fd);
            self.handles.remove(at);
        }
        let mut done = Vec::new();
        while let Some(i) = self.done.0.iter().position(|c| c.0 == id) {
            done.extend(self.done.0.remove(i).map(|c| c.1));
        }
        (stage.is_some() || !done.is_empty()).then_some(Cancelled {
            _stage: stage,
            _done: done,
        })
    }

    /// The oldest outcome the wait found.
    pub fn completed(&mut self) -> Option<Job> {
        self.done.0.pop_front().map(|(_, done)| Job(done))
    }

    /// Hand `event` of the handle at `at` on: to the module's events,
    /// or, for the runtime's own request, as its outcome (a response or
    /// a failure; anything else, and anything after the outcome, is
    /// dropped).
    pub(super) fn emit(&mut self, at: usize, event: Event) {
        if !self.handles[at].own {
            return self.push(at, event);
        }
        let h = &self.handles[at];
        let got = match event {
            Event::Response { msg, .. } => Ok(msg),
            Event::Failed { errno, .. } => Err(match h.kind {
                Kind::Opened { connecting: true } => Failure::Connect(errno),
                _ if errno == -1 => Failure::Protocol,
                _ => Failure::Io(errno),
            }),
            _ => return,
        };
        let id = h.id;
        if self.finish(id, got) {
            let h = &mut self.handles[at];
            h.closing = true;
            h.out.clear();
        }
    }

    /// The head of the response the handle at `at` reads, its body
    /// still to come: the request's outcome, unless it has one.
    pub(super) fn headed(&mut self, at: usize) {
        let id = self.handles[at].id;
        let Some(msg) = self.handles[at].inbound.take_head() else {
            return;
        };
        let Some(i) = self.client_at(id) else {
            return;
        };
        let stage = &mut self.clients[i].1.stage;
        if let Stage::Head(_) = stage {
            let Stage::Head(sink) = core::mem::replace(stage, Stage::Body(None)) else {
                unreachable!("matched above")
            };
            let done = Done::Head(sink, Ok(Arrival::Head(msg)));
            self.done.0.push_back((id, done));
        }
    }

    /// End the request on `id` with `got`, as its outcome or as its
    /// body's. False when it had ended already.
    fn finish(&mut self, id: u64, got: Result<Message, Failure>) -> bool {
        let Some(i) = self.client_at(id) else {
            return false;
        };
        let c = &mut self.clients[i].1;
        match c.stage {
            Stage::Ended(_) => return false,
            Stage::Body(None) => {
                c.stage = Stage::Ended(got.map(|m| m.body));
                return true;
            }
            Stage::Head(_) | Stage::Body(Some(_)) => {}
        }
        let done = match self.clients.swap_remove(i).1.stage {
            Stage::Head(sink) => Done::Head(sink, got.map(Arrival::Whole)),
            Stage::Body(Some(sink)) => Done::Body(sink, got.map(|m| m.body)),
            _ => unreachable!("matched above"),
        };
        self.done.0.push_back((id, done));
        true
    }

    /// The wait's limit, `limit` (-1: none) lowered to the nearest
    /// limit of a pending request, rounded up to a whole millisecond.
    pub(super) fn client_limit(&self, limit: i32) -> i32 {
        let now = monotonic_ticks();
        let hz = monotonic_hz();
        let mut out = limit;
        for (id, c) in &self.clients {
            let Some(by) = self.client_by(*id, c) else {
                continue;
            };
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
        let passed: Vec<u64> = (self.clients.iter())
            .filter(|(id, c)| self.client_by(*id, c).is_some_and(|by| now >= by))
            .map(|c| c.0)
            .collect();
        for id in passed {
            if let Some(at) = self.at(id) {
                let h = &mut self.handles[at];
                h.closing = true;
                h.out.clear();
                self.handles.recount(at);
            }
            self.finish(id, Err(Failure::Timeout));
        }
    }

    /// The limit the request on `id` waits against now: the
    /// handshake's while it lasts, else the whole request's; none once
    /// its body ended.
    fn client_by(&self, id: u64, c: &Client) -> Option<u64> {
        if let Stage::Ended(_) = c.stage {
            return None;
        }
        let connecting = (self.at(id))
            .is_some_and(|at| matches!(self.handles[at].kind, Kind::Opened { connecting: true }));
        Some(if connecting { c.connect_by } else { c.by })
    }
}
