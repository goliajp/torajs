//! Walk cursors registered on the Map / Set they walk.
//!
//! A walk remembers its position as an index into `entries[]`. Two
//! writes invalidate such an index: a compaction (`map_rehash`, run by
//! a `delete` that piles up tombstones or by a `set` that grows the
//! table) moves every live entry down past the tombstones before it,
//! and `clear` empties the array. A walk that kept the old index would
//! skip live entries after a compaction and every entry added after a
//! `clear` (§24.1.3.5 note: entries added during the walk are visited).
//!
//! So every walk registers its cursor on the Map's `cursors` chain for
//! as long as it walks, and the two writes rewrite every registered
//! position: compaction keeps insertion order, so the new index of the
//! entry a cursor stands before is the number of live entries ahead of
//! it; `clear` resets each position to 0.
//!
//! One record shape serves all walks — the stack record of an inline
//! `forEach`, the one a runtime kernel keeps on its own frame, and the
//! one embedded in a `MapIter` cell (at offset 8, so `map` sits where
//! the cycle collector reads an iterator's source):
//!
//! ```text
//! MapCursor (24 bytes)
//!   offset 0  : map  (*Map) — NULL when not registered
//!   offset 8  : pos  (i64)  — next entries[] index to look at
//!   offset 16 : next (*MapCursor) — chain link
//! ```
//!
//! Every open has exactly one close. A cursor that is never closed
//! leaves a dangling chain node behind, and the next compaction
//! writes through it. `__torajs_map_iter_next` closes the record on
//! the call that runs out; a walk left early closes it explicitly (the
//! inline lowering on its throw path, the runtime kernels from a drop
//! guard); an iterator cell closes when it runs out, when it is
//! released, and when the cycle collector breaks its source edge.
//! Closing is idempotent.

use core::ffi::c_void;

use crate::layout::{ENTRY_HASH_TOMBSTONE, Map};

/// One registered walk position; layout in the module doc. A record
/// the caller has not registered yet reads `map = NULL, pos = -1`.
#[repr(C)]
pub struct MapCursor {
    pub map: *mut Map,
    pub pos: i64,
    pub next: *mut MapCursor,
}

/// Byte size of [`MapCursor`] — what the inline lowering allocates on
/// the stack for one walk.
pub const MAP_CURSOR_SIZE: usize = 24;

impl MapCursor {
    /// Register `c` on `m` at position 0. A null `m` leaves `c`
    /// unregistered, which every step reads as an exhausted walk.
    ///
    /// # Safety
    /// `c` is writable and stays at this address until
    /// [`MapCursor::close`]; `m` is null or a live Map.
    pub unsafe fn open(c: *mut MapCursor, m: *mut Map) {
        unsafe {
            (*c).map = m;
            (*c).pos = 0;
            (*c).next = core::ptr::null_mut();
            if !m.is_null() {
                (*c).next = (*m).cursors;
                (*m).cursors = c;
            }
        }
    }

    /// Unlink `c` from its Map's chain; a no-op on an unregistered
    /// cursor, so closing twice is harmless.
    ///
    /// # Safety
    /// `c` is a cursor [`MapCursor::open`] initialised, and its Map,
    /// when non-null, is still allocated.
    pub unsafe fn close(c: *mut MapCursor) {
        unsafe {
            let m = (*c).map;
            if m.is_null() {
                return;
            }
            let mut link: *mut *mut MapCursor = &mut (*m).cursors;
            while !(*link).is_null() {
                if *link == c {
                    *link = (*c).next;
                    break;
                }
                link = &mut (**link).next;
            }
            debug_assert!((*m).cursors != c, "cursor still linked after close");
            (*c).map = core::ptr::null_mut();
            (*c).next = core::ptr::null_mut();
        }
    }

    /// Advance to the next live entry; answers its index and moves
    /// past it, or `None` once the walk has run off `n_used` (the
    /// cursor stays registered: a `set` after that can still extend
    /// the walk, as §24.1.3.5 asks of `forEach`).
    ///
    /// # Safety
    /// `c` is an open cursor.
    pub unsafe fn step(c: *mut MapCursor) -> Option<usize> {
        unsafe {
            let m = (*c).map;
            if m.is_null() {
                return None;
            }
            let n_used = (*m).n_used as usize;
            let mut i = (*c).pos as usize;
            while i < n_used {
                let at = i;
                i += 1;
                if (*(*m).entries.add(at)).hash != ENTRY_HASH_TOMBSTONE {
                    (*c).pos = i as i64;
                    return Some(at);
                }
            }
            (*c).pos = n_used as i64;
            None
        }
    }
}

/// Rewrite every cursor registered on `m` for a compaction of the
/// `old_used`-long entry array `old` (still allocated): a position
/// becomes the count of live entries before it.
///
/// # Safety
/// `m` is a live Map; `old` holds `old_used` entries.
pub(crate) unsafe fn remap_after_compact(
    m: *mut Map,
    old: *const crate::layout::MapEntry,
    old_used: u32,
) {
    unsafe {
        let mut c = (*m).cursors;
        while !c.is_null() {
            let end = ((*c).pos.max(0) as u64).min(u64::from(old_used)) as usize;
            let live = (0..end)
                .filter(|&k| (*old.add(k)).hash != ENTRY_HASH_TOMBSTONE)
                .count();
            (*c).pos = live as i64;
            c = (*c).next;
        }
    }
}

/// Reset every cursor registered on `m` to the start — `clear` emptied
/// `entries[]`, and whatever is added next is still to be visited.
///
/// # Safety
/// `m` is a live Map.
pub(crate) unsafe fn reset_after_clear(m: *mut Map) {
    unsafe {
        let mut c = (*m).cursors;
        while !c.is_null() {
            (*c).pos = 0;
            c = (*c).next;
        }
    }
}

/// `__torajs_map_cursor_close(c)` — unregister the walk record `c`.
///
/// # Safety
/// See [`MapCursor::close`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_cursor_close(c: *mut c_void) {
    unsafe { MapCursor::close(c as *mut MapCursor) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::create::__torajs_map_create;
    use crate::probe::map_rehash;

    fn fresh() -> MapCursor {
        MapCursor {
            map: core::ptr::null_mut(),
            pos: 0,
            next: core::ptr::null_mut(),
        }
    }

    // a map of `n` live entries whose key word is its insertion number;
    // written directly so no key codec is involved
    unsafe fn filled(n: u32) -> *mut Map {
        unsafe {
            let m = __torajs_map_create() as *mut Map;
            map_rehash(m, 64, 128);
            for k in 0..n {
                let e = (*m).entries.add(k as usize);
                (*e).hash = k + 1;
                (*e).key_anyv = u64::from(k);
            }
            (*m).n_used = n;
            (*m).n_entries = n;
            m
        }
    }

    unsafe fn tombstone(m: *mut Map, idx: usize) {
        unsafe {
            (*(*m).entries.add(idx)).hash = ENTRY_HASH_TOMBSTONE;
            (*m).n_entries -= 1;
        }
    }

    unsafe fn key_at(m: *mut Map, idx: usize) -> u64 {
        unsafe { (*(*m).entries.add(idx)).key_anyv }
    }

    #[test]
    fn layout_is_the_documented_one() {
        assert_eq!(core::mem::size_of::<MapCursor>(), MAP_CURSOR_SIZE);
        assert_eq!(core::mem::offset_of!(MapCursor, map), 0);
        assert_eq!(core::mem::offset_of!(MapCursor, pos), 8);
        assert_eq!(core::mem::offset_of!(MapCursor, next), 16);
    }

    #[test]
    fn compaction_keeps_the_walk_on_the_next_unvisited_key() {
        unsafe {
            let m = filled(40);
            let mut c = fresh();
            MapCursor::open(&mut c, m);
            let mut seen = Vec::new();
            for _ in 0..20 {
                let at = MapCursor::step(&mut c).unwrap();
                seen.push(key_at(m, at));
                tombstone(m, at);
            }
            // the compaction a delete triggers once tombstones pile up
            map_rehash(m, (*m).entries_cap, (*m).slots_count);
            assert_eq!(c.pos, 0);
            while let Some(at) = MapCursor::step(&mut c) {
                seen.push(key_at(m, at));
            }
            MapCursor::close(&mut c);
            assert_eq!(seen, (0..40).collect::<Vec<_>>());
            assert!((*m).cursors.is_null());
        }
    }

    #[test]
    fn compaction_counts_only_live_entries_ahead_of_the_cursor() {
        unsafe {
            let m = filled(10);
            let mut c = fresh();
            MapCursor::open(&mut c, m);
            for _ in 0..6 {
                MapCursor::step(&mut c).unwrap();
            }
            // two visited and one unvisited entry go
            tombstone(m, 1);
            tombstone(m, 4);
            tombstone(m, 8);
            map_rehash(m, (*m).entries_cap, (*m).slots_count);
            assert_eq!(c.pos, 4);
            let rest: Vec<u64> =
                core::iter::from_fn(|| MapCursor::step(&mut c).map(|at| key_at(m, at))).collect();
            assert_eq!(rest, vec![6, 7, 9]);
            MapCursor::close(&mut c);
        }
    }

    #[test]
    fn clear_rewinds_so_keys_added_afterwards_are_visited() {
        unsafe {
            let m = filled(3);
            let mut c = fresh();
            MapCursor::open(&mut c, m);
            assert!(MapCursor::step(&mut c).is_some());
            // what `clear` leaves behind, then one fresh insert
            core::ptr::write_bytes((*m).entries, 0, (*m).entries_cap as usize);
            (*m).n_used = 0;
            reset_after_clear(m);
            (*(*m).entries).hash = 1;
            (*(*m).entries).key_anyv = 7;
            (*m).n_used = 1;
            let at = MapCursor::step(&mut c).unwrap();
            assert_eq!(key_at(m, at), 7);
            assert!(MapCursor::step(&mut c).is_none());
            MapCursor::close(&mut c);
        }
    }

    #[test]
    fn close_unlinks_from_the_middle_of_the_chain() {
        unsafe {
            let m = filled(0);
            let (mut a, mut b, mut d) = (fresh(), fresh(), fresh());
            MapCursor::open(&mut a, m);
            MapCursor::open(&mut b, m);
            MapCursor::open(&mut d, m);
            MapCursor::close(&mut b);
            assert_eq!((*m).cursors, &mut d as *mut MapCursor);
            assert_eq!(d.next, &mut a as *mut MapCursor);
            MapCursor::close(&mut b);
            MapCursor::close(&mut d);
            MapCursor::close(&mut a);
            assert!((*m).cursors.is_null());
        }
    }
}
