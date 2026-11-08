//! §27.1.4.5 flatMap — the inner drive of a kind-FLAT_MAP helper cell.
//! Each mapped value opens its inner iterator through
//! GetIteratorFlattenable (REJECT-PRIMITIVES), the derivation
//! `Iterator.from` shares.

use crate::iter_any_await::AwaitMode;
use core::ffi::c_void;

use crate::iter_from::derive_flattenable;
use crate::iter_helper::{ALIVE_OFF, COUNTER_OFF, FN_OFF, INNER_OFF, UNDERLYING_OFF};
use crate::nanbox::{AnyValue, VALUE_UNDEFINED};
use crate::nanbox_ffi::__torajs_anyv_rc_dec;

unsafe extern "C" {
    fn __torajs_throw_check() -> i64;
}

/// §27.1.4.5 flatMap — one protocol step of the double loop: drain
/// the current inner iterator; else step the outer, map, and open
/// the next inner through GetIteratorFlattenable (REJECT-PRIMITIVES).
/// Same contract as `iter_helper_step`: 1 with `*out` owned, 0 on
/// done / pending throw.
///
/// # Safety
/// `ptr` is a live IterHelper cell of kind FLAT_MAP (alive already
/// checked by the caller); `out` is writable.
pub(crate) unsafe fn iter_flat_map_step(ptr: *mut c_void, out: *mut AnyValue) -> i64 {
    unsafe {
        let p = ptr.cast::<u8>();
        let underlying = (p.add(UNDERLYING_OFF) as *const u64).read();
        loop {
            let inner = (p.add(INNER_OFF) as *const u64).read();
            if inner != VALUE_UNDEFINED {
                let mut item: AnyValue = VALUE_UNDEFINED;
                let hit =
                    crate::iter_any_step::step_derived_iterator(inner, &mut item, AwaitMode::Sync);
                if hit == 1 {
                    *out = item;
                    return 1;
                }
                if __torajs_throw_check() != 0 {
                    // Step 5.b.ix.4.d — an inner abrupt completion
                    // closes the outer (under the stashed throw).
                    (p.add(ALIVE_OFF)).write(0);
                    crate::iter_any_close::iter_close_under_pending_throw(underlying);
                    return 0;
                }
                // Inner exhausted — release it and step the outer.
                __torajs_anyv_rc_dec(inner);
                (p.add(INNER_OFF) as *mut u64).write(VALUE_UNDEFINED);
            }
            let mut item: AnyValue = VALUE_UNDEFINED;
            let hit = crate::iter_helper_next::helper_underlying_step(ptr, &mut item);
            if hit == 0 {
                // Outer done or threw — either way this helper is
                // finished (the caller's throw check tells apart).
                (p.add(ALIVE_OFF)).write(0);
                return 0;
            }
            let counter = (p.add(COUNTER_OFF) as *const u64).read();
            (p.add(COUNTER_OFF) as *mut u64).write(counter + 1);
            let fn_av = (p.add(FN_OFF) as *const u64).read();
            let counter_av = crate::__torajs_anyv_box_from_pair(2, counter as i64) as u64;
            let argv = [item, counter_av];
            // §27.1.4.5 step 5.b — Call(mapper, undefined, …). The
            // cell holds the callable itself, so this is the
            // ordinary explicit-`this` kernel, which knows all three
            // of §7.2.3's shapes. Probing for a closure-cell pair
            // here found none for a Proxy mapper and read that as
            // "iterator exhausted": `.flatMap(proxyFn)` answered an
            // EMPTY sequence, with no throw.
            let mapped = crate::method_call_closure_dispatch::__torajs_any_call_with_this(
                fn_av,
                crate::nanbox::VALUE_UNDEFINED,
                argv.as_ptr(),
                2,
            );
            __torajs_anyv_rc_dec(item);
            if __torajs_throw_check() != 0 {
                // Step 5.b.iv — mapper threw: close the outer
                // (under the stashed throw), forward the throw.
                __torajs_anyv_rc_dec(mapped);
                (p.add(ALIVE_OFF)).write(0);
                crate::iter_any_close::iter_close_under_pending_throw(underlying);
                return 0;
            }
            match derive_flattenable(mapped, false) {
                Some(inner_it) => {
                    // The inner slot takes the derived reference;
                    // the mapped intermediate releases (when the
                    // value IS its own iterator the derive inc'd).
                    __torajs_anyv_rc_dec(mapped);
                    (p.add(INNER_OFF) as *mut u64).write(inner_it);
                }
                None => {
                    // Step 5.b.vi — not flattenable: close the
                    // outer (under the stashed TypeError), forward
                    // the TypeError.
                    __torajs_anyv_rc_dec(mapped);
                    (p.add(ALIVE_OFF)).write(0);
                    crate::iter_any_close::iter_close_under_pending_throw(underlying);
                    return 0;
                }
            }
        }
    }
}
