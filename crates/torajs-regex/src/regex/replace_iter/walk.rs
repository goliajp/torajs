//! The guarded entries of the inlined replace walk: the same
//! iterator, plus what [`super::super::walk_pin`] holds for it when
//! the caller asks — a reference to the regex, a registration on its
//! cell so a callback's `compile` parks the body the walk searches
//! with. The unguarded entries in the parent stay as they are.

use core::ffi::c_void;

use super::{
    __torajs_regex_replace_iter_close, __torajs_regex_replace_iter_init,
    __torajs_regex_replace_iter_next, ReplaceIter,
};
use crate::regex::RegExp;
use crate::regex::walk_pin::{WALK, enter, leave, moved_body};

/// Bytes the caller reserves for a [`WalkIter`].
pub const REPLACE_ITER_WALK_SIZE: usize = 112;

pub struct WalkIter {
    it: ReplaceIter,
    /// The receiver: lastIndex stores and the registration go here,
    /// whichever body the iterator searches with.
    cell: *mut RegExp,
    mode: i64,
    /// The cell's generation when the walk began.
    gen0: u32,
}

const _: () = assert!(core::mem::size_of::<WalkIter>() <= REPLACE_ITER_WALK_SIZE);

/// [`__torajs_regex_replace_iter_init`] under `mode`. The walk is
/// entered before the iterator is bound, so the close the caller
/// makes on every way out — the throw check right after this call
/// included — always has a walk to leave.
///
/// # Safety
///
/// `iter` points at [`REPLACE_ITER_WALK_SIZE`] writable, 8-aligned
/// bytes; `re_ptr` is a live `*RegExp` and `str_ptr` a live `*Str`
/// the caller holds for the walk.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_regex_replace_iter_init_walk(
    iter: *mut WalkIter,
    re_ptr: *const c_void,
    str_ptr: *const c_void,
    mode: i64,
) {
    let cell = re_ptr as *mut RegExp;
    unsafe {
        let gen0 = enter(cell, mode);
        (&raw mut (*iter).cell).write(cell);
        (&raw mut (*iter).mode).write(mode);
        (&raw mut (*iter).gen0).write(gen0);
        __torajs_regex_replace_iter_init(&raw mut (*iter).it, re_ptr, str_ptr);
    }
}

/// [`__torajs_regex_replace_iter_next`] after a callback that may have
/// swapped the cell's body: the walk moves to the body it began with.
/// Its matcher and the row width it reads stay that body's; the
/// iterator's lastIndex stores all happen before the first callback
/// (a walk that goes past its first match is global, and a global
/// one stores only in `init`), so they reach the cell.
///
/// # Safety
///
/// `iter` was written by [`__torajs_regex_replace_iter_init_walk`]
/// and not yet closed; `out` as for the unguarded entry.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_regex_replace_iter_next_walk(
    iter: *mut WalkIter,
    out: *mut i64,
    n_slots: i64,
) -> i64 {
    unsafe {
        let w = &mut *iter;
        if w.mode & WALK != 0
            && w.it.re == w.cell
            && let Some(b) = moved_body(w.cell, w.gen0)
        {
            w.it.re = b;
        }
        __torajs_regex_replace_iter_next(&raw mut w.it, out, n_slots)
    }
}

/// [`__torajs_regex_replace_iter_close`], then the walk leaves.
///
/// # Safety
///
/// `iter` was written by [`__torajs_regex_replace_iter_init_walk`]
/// and is closed exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_regex_replace_iter_close_walk(iter: *mut WalkIter) {
    unsafe {
        __torajs_regex_replace_iter_close(&raw mut (*iter).it);
        leave((*iter).cell, (*iter).mode);
    }
}
