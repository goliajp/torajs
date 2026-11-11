//! A function value's [[Prototype]] — the `Tag::Closure` arm of
//! `Object.getPrototypeOf(any)` (`reflect_proto.rs`), split out so the
//! per-kind answers have room to grow. Body verbatim; `None` falls to
//! the builtin-tag answer the parent reads for every other cell.

use core::ffi::c_void;

use crate::reflect::{PROTO_SLOT_KEY, VALUE_NULL_IMM};
use crate::reflect_proto::{dynobj_entry, dynobj_is_null_proto};

/// `torajs_rc::FLAG_FN_GENERATOR` mirror (Tag::Closure-private
/// header-flags bit 3, RFC 20260721 刀 2).
const FLAG_FN_GENERATOR_BIT: u16 = torajs_abi::FLAG_FN_GENERATOR;

/// Closure-cell lazy props slot — mirror of torajs-core
/// `ssa_lower.rs::CLOSURE_PROPS_OFF` (405-01: the expando dynobj is
/// what carries a re-parented function value's [[Prototype]] link).
const CLOSURE_PROPS_OFF: usize = torajs_abi::closure::PROPS_OFF;

unsafe extern "C" {
    /// torajs-anyvalue — a builtin ctor cell's non-Function parent
    /// (`0` = none; RFC 20260916-typedarray-intrinsic).
    fn __torajs_builtin_ctor_parent_value(cell: *const c_void) -> u64;
    // torajs-dispatch link seams over `genfn` / `asyncfn` (owned).
    fn __torajs_genfn_proto(kind: i64) -> u64;
    fn __torajs_asyncfn_proto() -> u64;
}

/// §27.3.3 / §27.4.3 / §27.7.3 — a generator, async generator or async
/// function's [[Prototype]] is its kind's prototype object, each behind
/// a link seam (torajs-dispatch), already owned on return; every other
/// closure keeps %Function.prototype% (the parent's builtin-tag answer).
///
/// # Safety
/// `dynobj` points to a live `Tag::Closure` cell.
pub(crate) unsafe fn closure_proto(dynobj: *const c_void) -> Option<u64> {
    // 405-01 substrate — a re-parented function value answers
    // its user [[Prototype]] link from the expando carrier
    // (the `\x00proto` entry `setPrototypeOf` wrote there);
    // an explicit null answers null. Untouched closures fall
    // to the builtin faces below.
    let props =
        unsafe { *(dynobj.cast::<u8>().add(CLOSURE_PROPS_OFF) as *const u64) } as *const c_void;
    if !props.is_null() {
        if unsafe { dynobj_is_null_proto(props) } {
            return Some(VALUE_NULL_IMM);
        }
        if let Some(own) = unsafe { dynobj_entry(props, PROTO_SLOT_KEY) } {
            return Some(own);
        }
    }
    let flags = unsafe { dynobj.cast::<u8>().add(6).cast::<u16>().read() };
    let is_async = flags & torajs_abi::FLAG_FN_ASYNC != 0;
    if flags & FLAG_FN_GENERATOR_BIT != 0 {
        return Some(unsafe { __torajs_genfn_proto(i64::from(is_async)) });
    }
    if is_async {
        return Some(unsafe { __torajs_asyncfn_proto() });
    }
    // §23.2.6 — `<Kind>Array`'s [[Prototype]] is the abstract
    // %TypedArray% constructor (an immortal interned cell).
    let parent = unsafe { __torajs_builtin_ctor_parent_value(dynobj) };
    if parent != 0 {
        return Some(parent);
    }
    None
}
