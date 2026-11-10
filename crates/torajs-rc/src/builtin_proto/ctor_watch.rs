//! Whether a user write has reached %Promise%'s own property dict since
//! its mint, and the promise-adoption gate built on it.
//!
//! The %Promise% constructor cell keeps its own entries in a dynobj
//! dict its mint allocates (the `@@species` accessor lives there). A
//! reader that answers SpeciesConstructor without performing the
//! [[Get]] has to know the dict still holds what the mint installed.
//! The mint registers the dict here; its address enters the user
//! note's filter, so an ordinary dynobj write pays nothing beyond the
//! filter test it already makes, and only the note's rare half compares
//! one address. The flag is never cleared.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// %Promise.prototype%'s slot, which is also the %Promise% constructor
/// cell's tag.
pub const PROMISE_PROTO_TAG: usize = 10;

static PROMISE_CTOR_DICT: AtomicUsize = AtomicUsize::new(0);
static PROMISE_CTOR_TOUCHED: AtomicBool = AtomicBool::new(false);

/// Watch `dict`, the own-property dict of the %Promise% constructor
/// cell; called once, before the cell is published.
pub fn watch_promise_ctor_dict(dict: *const c_void) {
    PROMISE_CTOR_DICT.store(dict as usize, Ordering::Relaxed);
    super::note_watched(dict as usize);
}

/// Raise the flag when `obj` is %Promise%'s dict (the user note's rare
/// half, on a write, define or delete).
pub(super) fn report_if_ctor_dict(obj: *const c_void) {
    if PROMISE_CTOR_DICT.load(Ordering::Relaxed) == obj as usize {
        PROMISE_CTOR_TOUCHED.store(true, Ordering::Relaxed);
    }
}

/// Whether %Promise%'s own dict changed after its mint.
#[inline]
pub fn promise_ctor_touched() -> bool {
    PROMISE_CTOR_TOUCHED.load(Ordering::Relaxed)
}

/// Whether resolving a promise with the native promise `cell` may skip
/// §27.2.1.3.2 steps 8-15 as written — the `then` read and the job's
/// `Call(then, cell, «resolve, reject»)` — and attach the settling
/// reaction directly, one job later. That is unobservable only while
/// `then` is the builtin's and the builtin `then` would construct its
/// derived promise with %Promise% itself: the cell has no own entries
/// (an own `then` or `constructor` lives in its expando bag), it is no
/// subclass instance (whose class prototype sits on the chain), and
/// neither %Promise.prototype% nor %Promise%'s own dict changed since
/// its mint (a patched `then`, a reassigned `constructor`, a redefined
/// `@@species`). A program that never wrote any of them pays a call
/// and four loads; an answer of false takes the spec's own steps. Out
/// of line: only a resolution with a native promise reaches it, and the
/// promise and any-lane settle sites share the one body.
///
/// # Safety
/// `cell` is a live Promise-tagged heap cell.
#[inline(never)]
pub unsafe fn promise_adopt_unobservable(cell: *const c_void) -> bool {
    let c = cell.cast::<u8>();
    // SAFETY: a live promise cell carries the universal header and the
    // expando-bag slot at the promise layout's offset
    let (props, flags) = unsafe {
        (
            c.add(torajs_abi::promise::PROPS_OFF)
                .cast::<*const c_void>()
                .read(),
            c.add(torajs_abi::HEADER_FLAGS_OFF).cast::<u16>().read(),
        )
    };
    props.is_null()
        && flags & torajs_abi::FLAG_SUBCLASSED == 0
        && !super::singletons_touched(1 << PROMISE_PROTO_TAG)
        && !promise_ctor_touched()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin_proto::patch_bits::__torajs_builtin_proto_note_user_key as note;

    // zeroed stand-ins for a dynobj dict and a promise cell: header
    // flags clear, no expando bag
    #[repr(align(16))]
    struct Cell([u64; 8]);

    #[test]
    fn a_user_write_reaches_only_the_watched_dict() {
        let dict = Cell([0; 8]);
        let other = Cell([0; 8]);
        let dict_p = (&dict as *const Cell).cast::<c_void>();
        let other_p = (&other as *const Cell).cast::<c_void>();
        watch_promise_ctor_dict(dict_p);
        assert!(!promise_ctor_touched());
        unsafe { note(other_p, core::ptr::null()) };
        assert!(!promise_ctor_touched());
        unsafe { note(dict_p, core::ptr::null()) };
        assert!(promise_ctor_touched());
    }

    #[test]
    fn a_subclass_instance_or_an_expando_bag_is_observable() {
        let mut cell = Cell([0; 8]);
        let p = (&cell as *const Cell).cast::<c_void>();
        let gate_open =
            !super::super::singletons_touched(1 << PROMISE_PROTO_TAG) && !promise_ctor_touched();
        assert_eq!(unsafe { promise_adopt_unobservable(p) }, gate_open);
        let base = cell.0.as_mut_ptr().cast::<u8>();
        unsafe {
            base.add(torajs_abi::HEADER_FLAGS_OFF)
                .cast::<u16>()
                .write(torajs_abi::FLAG_SUBCLASSED)
        };
        assert!(!unsafe { promise_adopt_unobservable(p) });
        unsafe {
            base.add(torajs_abi::HEADER_FLAGS_OFF)
                .cast::<u16>()
                .write(0);
            base.add(torajs_abi::promise::PROPS_OFF)
                .cast::<usize>()
                .write(0x10)
        };
        assert!(!unsafe { promise_adopt_unobservable(p) });
    }
}
