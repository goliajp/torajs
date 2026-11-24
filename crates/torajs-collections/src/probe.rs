//! Map slot table — robin-hood probing + rehash.
//!
//! Port of `runtime_map.c::{map_slot_insert, map_lookup_slot, map_rehash}`
//! (P4.3-b, 2026-05-23). Pure-Rust internals; the C-side `static`
//! copies stay until their consumer fns port (P4.3-c..-g).
//!
//! ## Robin-hood rules
//!
//! - **Probe distance** for a resident slot `s` at index `i` is
//!   `(i + cap - (hash(s) & mask)) & mask`.
//! - **Insert**: if the incoming key's probe distance exceeds the
//!   resident's, swap and continue with the displaced cell. Keeps
//!   max probe distance bounded by `log2(N)` typical.
//! - **Lookup early-termination**: if we out-probe the resident at
//!   `i` and it's NOT a tombstone, the key isn't anywhere later in
//!   the chain (since insertion would have displaced this resident).
//!   Robin-hood's signature optimization vs linear probing.
//!
//! Tombstones (slot-side `SLOT_TOMBSTONE`) are walked past on lookup
//! and on insert, and rehash drops them. A tombstone is never filled
//! or moved: the residents after it in a chain were placed while it
//! was a live key, so a key that took its slot could sit ahead of
//! residents probing further than it, and a lookup for one of those
//! would stop at that key and miss.

use core::ffi::c_void;

use crate::layout::{
    ENTRY_HASH_TOMBSTONE, MAP_LOAD_DENOM, MAP_LOAD_NUMER, Map, MapEntry, MapSlot, SLOT_EMPTY,
    SLOT_TOMBSTONE, slot_hash, slot_index, slot_make,
};

unsafe extern "C" {
    /// torajs-mmalloc libc-compat alloc/free — v0.7-A2 step 6b cutover.
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(n: usize) -> *mut c_void;
    #[link_name = "__torajs_libc_calloc"]
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    #[link_name = "__torajs_libc_free"]
    fn free(p: *mut c_void);
}

/// Insert `(hash, entry_idx)` into `slots[cap]`, stepping over
/// tombstones. Caller must size the array so load stays below
/// threshold (rehash ensures this for the live mutation paths), so an
/// empty slot is always reached.
///
/// # Safety
/// `slots` valid for `cap` writable `MapSlot` cells; `cap` is power
/// of 2; `hash` is non-zero (per `map_hash_key` contract); `entry_idx`
/// is a live index into the caller's `entries[]`.
pub(crate) unsafe fn map_slot_insert(slots: *mut MapSlot, cap: u32, hash: u32, idx: u32) {
    let mask = cap - 1;
    let mut i = hash & mask;
    let mut probe: u32 = 0;
    let mut cur_hash = hash;
    let mut cur_idx = idx;
    loop {
        let s = unsafe { *slots.add(i as usize) };
        // the two markers sit at the top of the index range, so a
        // resident costs the one compare it did before tombstones
        // were stepped over
        if slot_index(s) >= SLOT_TOMBSTONE {
            if slot_index(s) == SLOT_EMPTY {
                unsafe { *slots.add(i as usize) = slot_make(cur_hash, cur_idx) };
                return;
            }
            i = (i + 1) & mask;
            probe += 1;
            continue;
        }
        // Robin-hood: if the resident is closer to its ideal slot than
        // we are, displace it.
        let slot_ideal = slot_hash(s) & mask;
        let slot_probe = (i + cap - slot_ideal) & mask;
        if slot_probe < probe {
            let old_hash = slot_hash(s);
            let old_idx = slot_index(s);
            unsafe { *slots.add(i as usize) = slot_make(cur_hash, cur_idx) };
            cur_hash = old_hash;
            cur_idx = old_idx;
            probe = slot_probe;
        }
        i = (i + 1) & mask;
        probe += 1;
    }
}

/// Lookup outcome from [`map_lookup_slot`]. On a hit `slot_idx` is
/// the live key's slot, which `delete.rs` tombstones; on a miss it is
/// where the walk stopped and nothing reads it (an insert never takes
/// a tombstone, see the module doc). Query / set use `found` +
/// `entry_idx` + `hash`.
#[allow(dead_code)]
pub(crate) struct LookupResult {
    pub slot_idx: u32,
    pub entry_idx: u32,
    pub hash: u32,
    pub found: bool,
}

/// Walk slot table looking for `(tag, payload)`. Returns hash + the
/// live slot/entry index on a hit.
///
/// # Safety
/// `m` is a live `Map`; for `ANY_HEAP` payload, the heap pointer is
/// NULL or has a universal header.
pub(crate) unsafe fn map_lookup_slot(m: *const Map, tag: u8, payload: u64) -> LookupResult {
    let hash = unsafe { crate::hash::map_hash_key(tag, payload) };
    let slots_count = unsafe { (*m).slots_count };
    let mask = slots_count - 1;
    let mut i = hash & mask;
    let mut probe: u32 = 0;
    loop {
        let s = unsafe { *(*m).slots.add(i as usize) };
        let s_idx = slot_index(s);
        if s_idx == SLOT_EMPTY {
            return LookupResult {
                slot_idx: i,
                entry_idx: SLOT_EMPTY,
                hash,
                found: false,
            };
        }
        if s_idx == SLOT_TOMBSTONE {
            // walked past, never a reason to stop
        } else if slot_hash(s) == hash {
            let e = unsafe { (*m).entries.add(s_idx as usize) };
            let (e_key_tag, e_key_payload) =
                crate::key_decode::stored_pair(unsafe { (*e).key_anyv });
            let eq = unsafe { crate::eq::map_keys_equal(e_key_tag, e_key_payload, tag, payload) };
            if eq {
                return LookupResult {
                    slot_idx: i,
                    entry_idx: s_idx,
                    hash,
                    found: true,
                };
            }
        } else {
            // Robin-hood early termination: if we've out-probed this
            // resident and it isn't a tombstone, the key isn't later
            // in the chain either.
            let slot_ideal = slot_hash(s) & mask;
            let slot_probe = (i + slots_count - slot_ideal) & mask;
            if slot_probe < probe {
                return LookupResult {
                    slot_idx: i,
                    entry_idx: SLOT_EMPTY,
                    hash,
                    found: false,
                };
            }
        }
        i = (i + 1) & mask;
        probe += 1;
        if probe >= slots_count {
            return LookupResult {
                slot_idx: i,
                entry_idx: SLOT_EMPTY,
                hash,
                found: false,
            };
        }
    }
}

/// Rebuild `m`'s slot table + compact `entries[]` (drop entry-side
/// tombstones, preserve insertion order in the new array). Called
/// when `n_used` exhausts `entries_cap` or load factor crosses
/// threshold.
///
/// # Safety
/// `m` is a live `Map`; `new_entries_cap` ≥ live entry count;
/// `new_slots_count` is a power of 2 ≥ `MAP_SLOTS_INITIAL`.
pub(crate) unsafe fn map_rehash(m: *mut Map, new_entries_cap: u32, new_slots_count: u32) {
    let old_e = unsafe { (*m).entries };
    let old_used = unsafe { (*m).n_used };
    let new_e = unsafe {
        calloc(new_entries_cap as usize, core::mem::size_of::<MapEntry>()) as *mut MapEntry
    };
    let new_s = unsafe {
        malloc(new_slots_count as usize * core::mem::size_of::<MapSlot>()) as *mut MapSlot
    };
    for k in 0..new_slots_count as usize {
        unsafe { *new_s.add(k) = slot_make(0, SLOT_EMPTY) };
    }
    let mut new_used: u32 = 0;
    for k in 0..old_used as usize {
        let src = unsafe { old_e.add(k) };
        let src_hash = unsafe { (*src).hash };
        if src_hash == ENTRY_HASH_TOMBSTONE {
            continue;
        }
        // Copy entry as-is (Bitwise-copy is OK; refcounts unchanged,
        // we're just relocating the holding cell).
        unsafe { *new_e.add(new_used as usize) = core::ptr::read(src) };
        unsafe { map_slot_insert(new_s, new_slots_count, src_hash, new_used) };
        new_used += 1;
    }
    unsafe {
        // walks in progress stand at old indices; move them while the
        // old array still says where the tombstones were
        crate::cursor::remap_after_compact(m, old_e, old_used);
        free(old_e as *mut c_void);
        free((*m).slots as *mut c_void);
        (*m).entries = new_e;
        (*m).slots = new_s;
        (*m).entries_cap = new_entries_cap;
        (*m).slots_count = new_slots_count;
        (*m).n_used = new_used;
        (*m).n_tombstones = 0;
        (*m).generation = (*m).generation.wrapping_add(1);
        // n_entries unchanged — live count is invariant under rehash.
    }
}

/// Slot-side load check: does inserting one more entry push us over
/// the `MAP_LOAD_NUMER / MAP_LOAD_DENOM` (3/4) threshold?
///
/// Uses `n_entries + n_tombstones` (live entries + slot-side
/// tombstones) — both occupy a slot, so both count against load.
/// Distinct from `n_used` (which counts ENTRY-side tombstones not
/// slot-side ones; entries[] grow path uses n_used separately).
#[inline]
pub(crate) fn slot_load_exceeded(n_entries: u32, n_tombstones: u32, slots_count: u32) -> bool {
    (n_entries + n_tombstones + 1) * MAP_LOAD_DENOM > slots_count * MAP_LOAD_NUMER
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ANY_I64;

    /// A lookup by hash alone (the keys here have distinct hashes),
    /// with the early termination of [`map_lookup_slot`].
    fn finds(slots: &[MapSlot], hash: u32) -> bool {
        let cap = slots.len() as u32;
        let mask = cap - 1;
        let mut i = hash & mask;
        for probe in 0..cap {
            let s = slots[i as usize];
            match slot_index(s) {
                SLOT_EMPTY => return false,
                SLOT_TOMBSTONE => {}
                _ if slot_hash(s) == hash => return true,
                _ if (i + cap - (slot_hash(s) & mask)) & mask < probe => return false,
                _ => {}
            }
            i = (i + 1) & mask;
        }
        false
    }

    fn hash_of(k: u64) -> u32 {
        unsafe { crate::hash::map_hash_key(ANY_I64, k) }
    }

    fn insert(slots: &mut [MapSlot], hash: u32, idx: u32) {
        unsafe { map_slot_insert(slots.as_mut_ptr(), slots.len() as u32, hash, idx) };
    }

    fn tombstone(slots: &mut [MapSlot], hash: u32) {
        let at = slots
            .iter()
            .position(|s| slot_index(*s) != SLOT_TOMBSTONE && slot_hash(*s) == hash);
        slots[at.unwrap()] = slot_make(0, SLOT_TOMBSTONE);
    }

    #[test]
    fn an_insert_after_a_delete_keeps_every_key_reachable() {
        // the wrapped chain at the end of a 16-slot table: 1801 sits in
        // slot 0 ahead of 1796 and 1791; once it is deleted, 4752 (whose
        // chain also wraps) must not take its slot in front of them
        let mut slots = vec![slot_make(0, SLOT_EMPTY); 16];
        let keys = [1493, 1775, 1777, 1782, 1788, 1791, 1796, 1797, 1801];
        for (idx, &k) in keys.iter().enumerate() {
            insert(&mut slots, hash_of(k), idx as u32);
        }
        tombstone(&mut slots, hash_of(1801));
        insert(&mut slots, hash_of(4752), 9);
        for k in keys.iter().filter(|&&k| k != 1801).chain([&4752]) {
            assert!(finds(&slots, hash_of(*k)), "key {k} is unreachable");
        }
    }

    /// Rehash in place, as `map_rehash` does at the same size.
    fn rebuild(slots: &mut [MapSlot], live: &[u64]) {
        slots.iter_mut().for_each(|s| *s = slot_make(0, SLOT_EMPTY));
        for (idx, &k) in live.iter().enumerate() {
            insert(slots, hash_of(k), idx as u32);
        }
    }

    #[test]
    fn churn_keeps_every_live_key_reachable() {
        // keys inserted in rising order and deleted at random, a few
        // live at once, as a table of open connections is used; the
        // load bound and the compaction of the live paths hold throughout
        // (with the old insert a key went missing at step 6847)
        let mut slots = vec![slot_make(0, SLOT_EMPTY); 64];
        let mut live: Vec<u64> = Vec::new();
        let (mut tombs, mut next, mut seed) = (0usize, 0u64, 0x9e37_79b9_u64);
        for _ in 0..20_000 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let roll = (seed >> 33) as usize;
            if live.len() < 16 && (live.is_empty() || roll.is_multiple_of(2)) {
                if (live.len() + tombs + 1) * 4 > slots.len() * 3 {
                    rebuild(&mut slots, &live);
                    tombs = 0;
                }
                insert(&mut slots, hash_of(next), 0);
                live.push(next);
                next += 1 + (roll as u64 >> 8) % 3;
            } else {
                let k = live.swap_remove(roll % live.len());
                tombstone(&mut slots, hash_of(k));
                tombs += 1;
                if tombs > slots.len() / 4 {
                    rebuild(&mut slots, &live);
                    tombs = 0;
                }
            }
            for &k in &live {
                assert!(finds(&slots, hash_of(k)), "key {k} is unreachable");
            }
        }
    }
}
