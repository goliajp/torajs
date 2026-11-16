//! Where the open handles are kept: each in a slot of its own, reused
//! once the handle goes. An id is the slot number (low 24 bits) and the
//! slot's generation (high 29 bits), 53 bits in all so that a JS number
//! holds it exactly. The generation goes up each time the slot is
//! freed, so an id the module still holds after its socket went names
//! nothing rather than the socket that took the slot next. It skips 0
//! when it wraps, so no handle's id has generation 0 and no id is 0.
//!
//! The slab also keeps what the loop asks of the handles on every wait
//! without walking them: how many count toward keeping it alive, and
//! which closing handles have all their output written. Every change to
//! a handle's state ends in [`Slab::recount`], which moves those counts
//! and queues a handle that may go; [`Registry::reap`] frees the queued
//! ones, outside the dispatch of any socket's readiness.

use core::ops::{Index, IndexMut};

use torajs_syscall::close;

use super::io::linger;
use super::{Handle, Kind, Registry};
use crate::inbound::{Inbound, Side};

const SLOT_BITS: u32 = 24;
const SLOT_MASK: u64 = (1 << SLOT_BITS) - 1;
const GEN_MAX: u32 = (1 << 29) - 1;

/// What a handle counts toward: output to write or a handshake to end;
/// an HTTP socket that is not closing; a byte stream that is neither
/// closing nor ended by its peer; a request of the runtime's own that
/// is not closing. The last bit is not a count: closing with all
/// output written, so queued to go.
const OUT: u8 = 1;
const HTTP: u8 = 2;
const STREAM: u8 = 4;
const OWN: u8 = 8;
const GOES: u8 = 16;

/// The slot number of `id`.
pub(super) fn slot_of(id: u64) -> usize {
    (id & SLOT_MASK) as usize
}

#[derive(Debug)]
struct Slot {
    generation: u32,
    handle: Option<Box<Handle>>,
}

#[derive(Debug, Default)]
pub(super) struct Slab {
    slots: Vec<Slot>,
    /// Free slot numbers, the last freed on top.
    free: Vec<u32>,
    /// Handles counted by [`OUT`], [`HTTP`], [`STREAM`] and [`OWN`].
    counts: [u32; 4],
    /// Ids of handles that may go, maybe stale or no longer closing.
    goes: Vec<u64>,
}

fn bits(h: &Handle) -> u8 {
    let mut b = 0;
    if !h.out.is_empty() || matches!(h.kind, Kind::Opened { connecting: true }) {
        b |= OUT;
    }
    if h.closing {
        return b | if h.out.is_empty() { GOES } else { 0 };
    }
    match &h.stream {
        Some(s) if !s.peer_ended => b |= STREAM,
        Some(_) => {}
        None => b |= HTTP,
    }
    if h.own { b | OWN } else { b }
}

impl Slab {
    fn insert(&mut self, mut h: Handle) -> u64 {
        let at = match self.free.pop() {
            Some(at) => at as usize,
            None => {
                self.slots.push(Slot {
                    generation: 1,
                    handle: None,
                });
                self.slots.len() - 1
            }
        };
        // each handle holds a descriptor, and a process holds far fewer
        debug_assert!(at as u64 <= SLOT_MASK);
        let s = &mut self.slots[at];
        h.id = (u64::from(s.generation) << SLOT_BITS) | at as u64;
        let id = h.id;
        s.handle = Some(Box::new(h));
        self.recount(at);
        id
    }

    fn find(&self, id: u64) -> Option<usize> {
        let at = slot_of(id);
        let s = self.slots.get(at)?;
        (s.handle.is_some() && u64::from(s.generation) == id >> SLOT_BITS).then_some(at)
    }

    /// Free the slot at `at`, answering its handle.
    pub(super) fn remove(&mut self, at: usize) -> Box<Handle> {
        let s = &mut self.slots[at];
        let h = s.handle.take().unwrap();
        s.generation = s.generation % GEN_MAX + 1;
        self.free.push(at as u32);
        self.count(h.counted, 0);
        h
    }

    /// Bring the counts up to the state of the handle at `at`, and
    /// queue it to go once it is closing with all output written.
    pub(super) fn recount(&mut self, at: usize) {
        let h = &mut self[at];
        let (was, now) = (h.counted, bits(h));
        h.counted = now;
        let id = h.id;
        if now & GOES != 0 && was & GOES == 0 {
            self.goes.push(id);
        }
        self.count(was, now);
    }

    fn count(&mut self, was: u8, now: u8) {
        for (i, n) in self.counts.iter_mut().enumerate() {
            let bit = 1 << i;
            match (was & bit != 0, now & bit != 0) {
                (false, true) => *n += 1,
                (true, false) => *n -= 1,
                _ => {}
            }
        }
    }

    /// Whether some handle keeps the loop alive, with the module
    /// `waiting` on its events and the stream loop on `streams`'.
    pub(super) fn alive(&self, waiting: bool, streams: bool) -> bool {
        let [out, http, stream, own] = self.counts;
        out > 0 || own > 0 || (waiting && http > 0) || (streams && stream > 0)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Handle> {
        self.slots.iter().filter_map(|s| s.handle.as_deref())
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.free.len() == self.slots.len()
    }
}

impl Index<usize> for Slab {
    type Output = Handle;
    fn index(&self, at: usize) -> &Handle {
        self.slots[at].handle.as_deref().unwrap()
    }
}

impl IndexMut<usize> for Slab {
    fn index_mut(&mut self, at: usize) -> &mut Handle {
        self.slots[at].handle.as_deref_mut().unwrap()
    }
}

impl Registry {
    pub(super) fn add(&mut self, fd: i32, kind: Kind, side: Side) -> u64 {
        self.handles.insert(Handle {
            id: 0,
            fd,
            kind,
            inbound: Inbound::new(side),
            out: Vec::new(),
            closing: false,
            drain: false,
            own: false,
            stream: None,
            counted: 0,
        })
    }

    pub(super) fn at(&self, id: u64) -> Option<usize> {
        self.handles.find(id)
    }

    /// An id for a request that failed before it had a socket: its
    /// generation is 0, so it never names a handle.
    pub(super) fn socketless_id(&mut self) -> u64 {
        self.socketless = self.socketless % SLOT_MASK + 1;
        self.socketless
    }

    /// Drop every queued handle still closing with all output written,
    /// in this order: its writing side ends and what already arrived is
    /// read off (a connection), the descriptor closes, the handle is
    /// freed and its slot's generation goes up. A connection ends its
    /// writing side first, so the peer reads everything before the end.
    pub(super) fn reap(&mut self) {
        for id in core::mem::take(&mut self.handles.goes) {
            let Some(at) = self.at(id) else {
                continue;
            };
            let h = &mut self.handles[at];
            if !(h.closing && h.out.is_empty()) {
                // written to again; queued anew once it is all out
                h.counted &= !GOES;
                continue;
            }
            if !matches!(h.kind, Kind::Listener { .. }) {
                linger(h.fd);
            }
            let _ = close(h.fd);
            self.handles.remove(at);
        }
    }

    /// The answer of [`Registry::has_wants`] by walking every handle,
    /// against which the counts are checked.
    pub(super) fn scan_wants(&self, waiting: bool) -> bool {
        use super::io::{resting, wants};
        self.handles.iter().any(|h| {
            let waiting = self.waits_on(h, waiting);
            wants(h, waiting) != 0 || resting(h, waiting)
        })
    }
}

#[cfg(test)]
mod tests {
    use torajs_syscall::spawn::{PollFd, poll};

    use super::super::Registry;
    use super::slot_of;

    /// One wait as the host loop makes it, with both loops waiting.
    fn step(reg: &mut Registry) -> bool {
        reg.stream_waiting = true;
        let mut fds: Vec<PollFd> = Vec::new();
        let _ = reg.arm(true, |fd, events| {
            fds.push(PollFd {
                fd,
                events,
                revents: 0,
            });
            (fds.len() - 1) as u32
        });
        if fds.is_empty() {
            return false;
        }
        poll(&mut fds).unwrap();
        reg.dispatch(|slot| fds[slot as usize].revents);
        true
    }

    #[test]
    fn an_id_from_a_slot_reused_300_times_names_nothing() {
        let mut reg = Registry::default();
        let first = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
        reg.close(first);
        let mut last = first;
        for _ in 0..300 {
            last = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
            assert_eq!(slot_of(last), slot_of(first));
            assert_ne!(last, first);
            reg.close(last);
        }
        let now = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
        assert_eq!(slot_of(now), slot_of(first));
        // the old ids are gone; the slot's new one is not
        assert_eq!(reg.send(first, b"x", false, false), None);
        assert_eq!(reg.send(last, b"x", false, false), None);
        assert!(reg.local_port(first).is_err() && reg.local_port(now).is_ok());
        assert!(!reg.stream_end(first));
        reg.close(now);
        assert!(reg.is_idle());
    }

    #[test]
    fn the_counts_agree_with_a_walk_over_every_handle() {
        let mut reg = Registry::default();
        let check = |reg: &mut Registry| {
            for streams in [false, true] {
                reg.stream_waiting = streams;
                for waiting in [false, true] {
                    assert_eq!(reg.has_wants(waiting), reg.scan_wants(waiting));
                }
            }
            reg.stream_waiting = false;
        };
        check(&mut reg);
        let http = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
        let stream = reg.stream_listen([127, 0, 0, 1], 0, 4).unwrap();
        check(&mut reg);
        let port = reg.local_port(http).unwrap();
        let client = reg.connect([127, 0, 0, 1], port).unwrap();
        check(&mut reg);
        assert!(reg.head(client, 0, "GET", "/", &[], -2.0).is_ok());
        check(&mut reg);
        let port = reg.local_port(stream).unwrap();
        let s = reg.stream_connect([127, 0, 0, 1], port).unwrap();
        check(&mut reg);
        let _ = reg.send(s, b"hello", false, false);
        check(&mut reg);
        assert!(reg.stream_end(s));
        check(&mut reg);
        reg.close(client);
        check(&mut reg);
        reg.stream_destroy(s);
        check(&mut reg);
        reg.close(http);
        reg.close(stream);
        check(&mut reg);
        // the closed client still has its head to write
        while step(&mut reg) {
            check(&mut reg);
        }
        assert!(reg.is_idle() && !reg.has_wants(true));
    }
}
