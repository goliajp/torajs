//! A runtime kernel's walk over a Map / Set's entries.
//!
//! The walk position is a record registered on the Map it walks
//! (torajs-collections `cursor`), so a compaction or `clear` that a
//! callback triggers mid-walk moves the position with the entries
//! instead of leaving it at a stale index. The record must stay
//! registered exactly as long as the walk: [`MapWalk`] borrows it for
//! that long and closes it when dropped, on every way out of the
//! kernel. A kernel that releases the walked Map itself must drop the
//! walk first.

use core::ffi::c_void;
use core::ptr::null_mut;

unsafe extern "C" {
    /// torajs-collections — advance a walk record (`map = NULL,
    /// pos = -1` registers it on the first call); out pairs are
    /// borrows.
    fn __torajs_map_iter_next(
        m: *const c_void,
        rec: *mut WalkRecord,
        out_k_tag: *mut i64,
        out_k_payload: *mut i64,
        out_v_tag: *mut i64,
        out_v_payload: *mut i64,
    ) -> i64;
    /// torajs-collections — unregister a walk record (no-op when it
    /// is not registered).
    fn __torajs_map_cursor_close(rec: *mut WalkRecord);
}

/// The collections `MapCursor` layout: map, position, chain link.
#[repr(C)]
pub(crate) struct WalkRecord {
    map: *mut c_void,
    pos: i64,
    next: *mut c_void,
}

impl WalkRecord {
    /// A record not registered on any Map yet.
    pub(crate) const fn new() -> Self {
        WalkRecord {
            map: null_mut(),
            pos: -1,
            next: null_mut(),
        }
    }
}

/// One live entry: key tag, key payload, value tag, value payload —
/// all borrowed from the entry.
pub(crate) type Entry = (i64, i64, i64, i64);

/// A walk over `m`'s live entries in insertion order.
pub(crate) struct MapWalk<'a> {
    m: *const c_void,
    rec: &'a mut WalkRecord,
}

impl<'a> MapWalk<'a> {
    /// Start a walk over `m` through `rec`.
    pub(crate) fn new(m: *const c_void, rec: &'a mut WalkRecord) -> Self {
        MapWalk { m, rec }
    }

    /// The next live entry, or `None` once the walk has run out.
    ///
    /// # Safety
    /// The walked Map is live.
    pub(crate) unsafe fn next(&mut self) -> Option<Entry> {
        let (mut kt, mut kp, mut vt, mut vp) = (0i64, 0i64, 0i64, 0i64);
        let hit =
            unsafe { __torajs_map_iter_next(self.m, self.rec, &mut kt, &mut kp, &mut vt, &mut vp) };
        (hit != 0).then_some((kt, kp, vt, vp))
    }
}

impl Drop for MapWalk<'_> {
    fn drop(&mut self) {
        // the walked Map outlives the walk (kernels drop the walk
        // before releasing a Map they walk)
        unsafe { __torajs_map_cursor_close(self.rec) }
    }
}
