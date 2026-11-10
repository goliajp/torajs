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
}

/// RFC 20260721 刀 2 — a generator-factory cell's [[Prototype]] is
/// %GeneratorFunction.prototype% (§27.3.2), the genfn trio singleton
/// (already owned on return); every other closure keeps
/// %Function.prototype% (the parent's builtin-tag answer).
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
    if flags & FLAG_FN_GENERATOR_BIT != 0 {
        return Some(unsafe { crate::genfn::__torajs_genfn_proto(0) });
    }
    // §23.2.6 — `<Kind>Array`'s [[Prototype]] is the abstract
    // %TypedArray% constructor (an immortal interned cell).
    let parent = unsafe { __torajs_builtin_ctor_parent_value(dynobj) };
    if parent != 0 {
        return Some(parent);
    }
    None
}
