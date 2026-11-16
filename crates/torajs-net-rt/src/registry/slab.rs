//! Where the open handles are kept: each in a slot of its own, reused
//! once the handle goes. An id is the slot number (low 24 bits) and the
//! slot's generation (high 29 bits), 53 bits in all so that a JS number
//! holds it exactly. The generation goes up each time the slot is
//! freed, so an id the module still holds after its socket went names
//! nothing rather than the socket that took the slot next. It skips 0
//! when it wraps, so no handle's id has generation 0 and no id is 0.

use core::ops::{Index, IndexMut};

use torajs_syscall::close;

use super::io::linger;
use super::{Handle, Kind, Registry};
use crate::inbound::{Inbound, Side};

const SLOT_BITS: u32 = 24;
const SLOT_MASK: u64 = (1 << SLOT_BITS) - 1;
const GEN_MAX: u32 = (1 << 29) - 1;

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
        h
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

    /// Drop every closing handle whose output is written, in this
    /// order: its writing side ends and what already arrived is read
    /// off (a connection), the descriptor closes, the handle is freed
    /// and its slot's generation goes up. A connection ends its writing
    /// side first, so the peer reads everything before the end.
    pub(super) fn reap(&mut self) {
        let gone: Vec<u64> = (self.handles.iter())
            .filter(|h| h.closing && h.out.is_empty())
            .map(|h| h.id)
            .collect();
        for id in gone {
            let at = slot_of(id);
            let h = &self.handles[at];
            if !matches!(h.kind, Kind::Listener { .. }) {
                linger(h.fd);
            }
            let _ = close(h.fd);
            self.handles.remove(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Registry;
    use super::slot_of;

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
}
