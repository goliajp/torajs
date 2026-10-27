//! ES §13.4.4 / §13.4.5 — the update expressions (`x++`, `x--`) over
//! an `any`-typed slot.
//!
//! The typed lanes lower `x++` inline: load, add one at the slot's own
//! width, store. An `any` slot cannot, because §13.4.4.1 puts a
//! ToNumeric between the load and the add — the operand may be a
//! string, a boolean, or an object with `valueOf`, and it must be
//! coerced exactly ONCE (a second coercion would call `valueOf` twice,
//! which is observable). It also decides which numeric domain the add
//! happens in: a BigInt increments as a BigInt, everything else as a
//! Number, and the two must not be mixed.
//!
//! So the whole read-modify-write lives here rather than being spread
//! across the lowering: the slot pointer comes in, the reference
//! counting on the replaced value stays next to the store, and the
//! caller receives the old value already coerced — which is what the
//! expression evaluates to (`let s = "5"; s++` answers the NUMBER 5,
//! not the string).

use core::ffi::c_void;

use super::*;
use crate::arith_bigint::heap_bigint_ptr;
use crate::arith_operand::numeric_operand_to_primitive;
use crate::loose_eq::bigint_ffi;

/// `ArithOp::Sub`'s wire value in [`crate::arith::any_arith`]'s op
/// encoding — the update step rides subtraction in both directions
/// (`x - -1` for `++`, `x - 1` for `--`) because it is the pure
/// numeric operator: `+` would concatenate when the operand coerces
/// to a string.
const OP_SUB: i64 = 0;

unsafe extern "C" {
    fn __torajs_throw_check() -> i64;
}

/// Read `*slot`, coerce it per ToNumeric, write back the incremented
/// (or decremented) value, and answer the coerced OLD value.
///
/// `is_inc` is 1 for `++` and 0 for `--`.
///
/// The returned value is owned by the caller. The value the slot holds
/// at the store (which a `valueOf` may have replaced) is released here.
///
/// # Safety
///
/// `slot` must point to a live, initialised `AnyValue` that this call
/// is allowed to overwrite.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_incr_slot(slot: *mut AnyValue, is_inc: i64) -> AnyValue {
    // SAFETY: caller invariant — slot is live and initialised.
    let cur = unsafe { *slot };
    // An immediate runs no user code under ToNumeric and owns nothing,
    // so the slot still holds it when the step comes back.
    if !crate::nanbox::is_cell(cur) {
        // SAFETY: cur is a live AnyValue.
        let Some((old, new)) = (unsafe { step_numeric(cur, is_inc) }) else {
            return VALUE_UNDEFINED;
        };
        // SAFETY: caller invariant — slot is writable.
        unsafe { *slot = new };
        return old;
    }
    // A cell's ToNumeric may call a `valueOf` that stores into this
    // same slot, releasing the slot's stake in `cur` while the step is
    // still reading it: hold a stake of our own across the step, and
    // release whatever the slot holds once it is over.
    let held = __torajs_anyv_retain(cur);
    // SAFETY: held is a live AnyValue we own a stake in.
    let stepped = unsafe { step_numeric(held, is_inc) };
    if let Some((_, new)) = stepped {
        // SAFETY: caller invariant — slot is live; it may have been
        // rewritten by the ToNumeric above.
        let now = unsafe { *slot };
        // SAFETY: now is the slot's own stake, replaced by `new`.
        unsafe { crate::nanbox_ffi::__torajs_anyv_rc_dec(now) };
        // SAFETY: caller invariant — slot is writable.
        unsafe { *slot = new };
    }
    // SAFETY: the stake taken above.
    unsafe { crate::nanbox_ffi::__torajs_anyv_rc_dec(held) };
    match stepped {
        Some((old, _)) => old,
        None => VALUE_UNDEFINED,
    }
}

/// The value-shaped face of the same §13.4.4.1 step — no slot, so the
/// member update lane can compose it between its own GetV and PutValue
/// (`(o: any).f++` has no slot pointer to hand over: the store must go
/// back through the member-set kernel with its accessor / refusal
/// semantics). Coerces `cur` per ToNumeric exactly once, writes the
/// coerced OLD value to `old_out`, and answers the stepped NEW value.
///
/// Both `*old_out` and the returned value are owned by the caller;
/// `cur` is borrowed. A failed BigInt mint answers undefined in both
/// positions (mirrors the slot form's bail).
///
/// # Safety
///
/// `cur` is a live AnyValue; `old_out` points at writable storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_incr_value(
    cur: AnyValue,
    is_inc: i64,
    old_out: *mut AnyValue,
) -> AnyValue {
    // SAFETY: cur is a live AnyValue.
    let Some((old, new)) = (unsafe { step_numeric(cur, is_inc) }) else {
        // SAFETY: caller invariant — old_out is writable.
        unsafe { *old_out = VALUE_UNDEFINED };
        return VALUE_UNDEFINED;
    };
    // SAFETY: caller invariant — old_out is writable.
    unsafe { *old_out = old };
    new
}

/// ToNumeric + step core shared by the slot and value faces above:
/// answers `(old, new)`, both owned, with the coercion run exactly
/// once and the step taken in the operand's own numeric domain
/// (§6.1.6.2 — a BigInt steps as a BigInt, everything else as a
/// Number, decided after ToPrimitive). `None` = a BigInt operand mint
/// failed or ToNumeric threw (a user `valueOf`); callers bail without
/// storing — §13.4.4.1 runs no PutValue after an abrupt ToNumeric.
///
/// # Safety
///
/// `cur` is a live AnyValue.
unsafe fn step_numeric(cur: AnyValue, is_inc: i64) -> Option<(AnyValue, AnyValue)> {
    if let Some(pair) = step_inline_number(cur, is_inc) {
        return Some(pair);
    }
    let tag = __torajs_anyv_unbox_tag(cur);
    let value = __torajs_anyv_unbox_value(cur);
    // §7.1.3 step 1 — ToPrimitive(number) before the domain is known:
    // an object whose `valueOf` answers a BigInt steps as a BigInt.
    // An object operand comes back as its owned primitive; everything
    // else passes through untouched.
    // SAFETY: tag / value came out of a live AnyValue.
    let (tag, value, prim) = unsafe { numeric_operand_to_primitive(tag, value) };
    if tag == i64::MIN {
        return None;
    }
    // SAFETY: tag / value are a live pair.
    match unsafe { heap_bigint_ptr(tag, value) } {
        // SAFETY: cell is the live BigInt of the pair; prim is ours.
        Some(cell) => unsafe { step_bigint(cur, cell, prim, is_inc) },
        // SAFETY: tag / value are a live primitive pair; prim is ours.
        None => unsafe { step_number(cur, tag, value, prim, is_inc) },
    }
}

/// A number is its own ToNumeric: the old value is `cur` itself and
/// the step boxes the way the arith kernel would (an int32 that leaves
/// the int32 range becomes a double).
fn step_inline_number(cur: AnyValue, is_inc: i64) -> Option<(AnyValue, AnyValue)> {
    if crate::nanbox::is_int32(cur) {
        let n = crate::nanbox::as_int32(cur) as i64 + if is_inc != 0 { 1 } else { -1 };
        let new = match i32::try_from(n) {
            Ok(n32) => crate::nanbox::box_int32(n32),
            Err(_) => box_double(n as f64),
        };
        return Some((cur, new));
    }
    if crate::nanbox::is_double(cur) {
        let d = crate::nanbox::as_double(cur) + if is_inc != 0 { 1.0 } else { -1.0 };
        return Some((cur, box_double(d)));
    }
    None
}

/// The primitive an object operand yielded, released on a path that
/// does not hand it on.
unsafe fn release_prim(prim: Option<AnyValue>) {
    if let Some(p) = prim {
        // SAFETY: the primitive is the caller's to release.
        unsafe { crate::nanbox_ffi::__torajs_anyv_rc_dec(p) };
    }
}

/// BigInt lane — ToNumeric is the identity, and the step must stay in
/// the BigInt domain (§6.1.6.2). Mixing in a Number 1 here is exactly
/// the TypeError the arith kernel raises for `1n - 1`, so the operand
/// is minted as a BigInt.
unsafe fn step_bigint(
    cur: AnyValue,
    cell: *const c_void,
    prim: Option<AnyValue>,
    is_inc: i64,
) -> Option<(AnyValue, AnyValue)> {
    // SAFETY: pure FFI; mints a fresh rc=1 cell.
    let one = unsafe { bigint_ffi::__torajs_bigint_from_number(1.0) };
    if one.is_null() {
        unsafe { release_prim(prim) };
        return None;
    }
    let kernel = if is_inc != 0 {
        bigint_ffi::__torajs_bigint_add
    } else {
        bigint_ffi::__torajs_bigint_sub
    };
    // SAFETY: both are live BigInt cells.
    let out = unsafe { kernel(cell, one as *const c_void) };
    // SAFETY: the minted operand is ours to release.
    unsafe { bigint_ffi::__torajs_bigint_drop(one as *mut c_void) };
    if out.is_null() {
        unsafe { release_prim(prim) };
        return None;
    }
    // The answer is the coerced old value: the primitive an object
    // yielded (its stake passes on), or a stake of the caller's own in
    // the BigInt `cur` already is.
    let old = prim.unwrap_or_else(|| __torajs_anyv_retain(cur));
    Some((old, box_void_ptr(out as *mut c_void)))
}

/// Number lane — `x - 0` performs ToNumber once and boxes the result
/// under the kernel's own i64 / f64 convention, so the old value never
/// needs a second coercion. The step then runs against that
/// already-numeric value.
unsafe fn step_number(
    cur: AnyValue,
    tag: i64,
    value: i64,
    prim: Option<AnyValue>,
    is_inc: i64,
) -> Option<(AnyValue, AnyValue)> {
    // SAFETY: tag / value are a live primitive pair.
    let old = unsafe { any_arith(OP_SUB, tag, value, AnySlotTag::I64 as i64, 0) };
    // any_arith only borrows; a ShortStr operand materialized an owned
    // rc=1 Str in the unbox above (546-02 M1 family — `let s = "1";
    // s++` leaked one per step).
    if prim.is_none() && crate::nanbox::is_short_str(cur) && value != 0 {
        // SAFETY: the materialization is ours to release.
        unsafe { crate::__torajs_value_drop_heap(value as *mut c_void) };
    }
    unsafe { release_prim(prim) };
    // SAFETY: pure TLS read.
    if unsafe { __torajs_throw_check() } != 0 {
        unsafe { crate::nanbox_ffi::__torajs_anyv_rc_dec(old) };
        return None;
    }
    let step: i64 = if is_inc != 0 { -1 } else { 1 };
    let old_tag = __torajs_anyv_unbox_tag(old);
    let old_value = __torajs_anyv_unbox_value(old);
    // SAFETY: old is a live numeric AnyValue.
    let new = unsafe { any_arith(OP_SUB, old_tag, old_value, AnySlotTag::I64 as i64, step) };
    Some((old, new))
}
