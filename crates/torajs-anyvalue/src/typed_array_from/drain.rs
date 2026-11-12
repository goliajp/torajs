//! Step 5.a of [`super`]: IteratorToList, over a user iterator or a
//! builtin iterable.

use super::{__torajs_throw_check, release_all};
use crate::iter_any_get_method::generic_iter_step;
use crate::nanbox::{AnyValue, VALUE_UNDEFINED};
use crate::nanbox_ffi::__torajs_anyv_rc_dec;

/// Step 5.a IteratorToList over a user iterator — every element
/// owned. `None` = a step threw (the collected prefix is released;
/// an abrupt IteratorStep propagates without a close).
pub(super) unsafe fn drain_user_iterator(it: AnyValue) -> Option<Vec<AnyValue>> {
    unsafe {
        let mut values = Vec::new();
        let mut out: AnyValue = VALUE_UNDEFINED;
        loop {
            let live = generic_iter_step(it, &mut out, crate::iter_any_await::AwaitMode::Sync);
            if __torajs_throw_check() != 0 {
                release_all(values);
                return None;
            }
            if live == 0 {
                return Some(values);
            }
            values.push(out);
        }
    }
}

/// Step 5.a over a builtin iterable (a string / array / Map / Set /
/// iterator cell with no user override) — the plain cascade.
pub(super) unsafe fn drain_builtin_iterable(source: AnyValue) -> Option<Vec<AnyValue>> {
    unsafe {
        let mut values = Vec::new();
        let mut idx: i64 = 0;
        let mut iter_slot: AnyValue = VALUE_UNDEFINED;
        let mut out: AnyValue = VALUE_UNDEFINED;
        loop {
            let live =
                crate::iter_any::__torajs_any_iter_next(source, &mut idx, &mut iter_slot, &mut out);
            if __torajs_throw_check() != 0 {
                __torajs_anyv_rc_dec(iter_slot);
                release_all(values);
                return None;
            }
            if live == 0 {
                __torajs_anyv_rc_dec(iter_slot);
                return Some(values);
            }
            values.push(out);
        }
    }
}
