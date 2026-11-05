//! 403-03 — the Any → callable-cell coercion for fn-typed RETURN
//! boundaries (`function take(f: any): (a: number) => number {
//! return f }`): `effective_ret_ty` upgrades the declared FnSig to
//! Closure when the body returns an `any` binding, and the return
//! site funnels the box through this kernel instead of handing its
//! raw bits over as a pointer.
//!
//! A callable cell (§7.2.3 IsCallable: a closure cell, a class object,
//! a Proxy over a callable target) transfers the box's +1 stake to the
//! returned pointer verbatim — a cell box IS the raw pointer, made
//! explicit here rather than relied on as a bit-pattern coincidence.
//! Anything else (a number, a string, a non-callable object) answers
//! the immortal undefined sentinel, the find-miss shape: the call
//! site's undefable-heap guard turns the later CALL into a catchable
//! TypeError — the right phase (§13.3.6 the throw fires at call
//! time; returning the value itself never throws). The non-callable
//! box's own stake settles here.

use crate::__torajs_anyv_rc_dec;
use crate::nanbox::{AnyValue, as_void_ptr};

/// C-ABI face for `coerce_to_ret`'s Any→Closure arm.
///
/// # Safety
///
/// `v` is a live Any box; a cell payload points at a valid heap
/// block whose header is readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_to_callable_cell(v: AnyValue) -> *mut u8 {
    // SAFETY: caller invariant — a cell box's payload is a live heap
    // block headed by HeapHeader.
    if unsafe { crate::construct::is_callable(v) } {
        return as_void_ptr(v) as *mut u8;
    }
    // Not callable: settle the box's stake (no-op for inline
    // payloads), answer the sentinel.
    unsafe { __torajs_anyv_rc_dec(v) };
    torajs_rc::undef_cell::undef_cell_ptr()
}
