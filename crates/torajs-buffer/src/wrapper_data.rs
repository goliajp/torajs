//! A primitive wrapper's own value, for the injected `structuredClone`
//! (HTML §2.7.3 StructuredSerializeInternal copies a Number object's
//! [[NumberData]] and a Boolean object's [[BooleanData]]). `Number(v)`
//! and `Number.prototype.valueOf.call(v)` would run an own or patched
//! `valueOf`; the clone reads the cell instead.

use torajs_abi::wrapper::VALUE_OFF;
use torajs_anyvalue::nanbox::{AnyValue, as_void_ptr, is_cell};
use torajs_rc::Tag;

fn cell_of(av: AnyValue, tag: Tag) -> Option<*const u8> {
    if !is_cell(av) {
        return None;
    }
    let p = as_void_ptr(av).cast::<u8>();
    // SAFETY: a cell starts with the heap header, its tag at +4
    let t = unsafe { p.add(4).cast::<u16>().read() };
    (t == tag as u16).then_some(p.cast_const())
}

/// The bits of a Number object's [[NumberData]], or of NaN for any
/// other value. Returned as an integer: the lowering reinterprets it.
///
/// # Safety
/// `av` is a live AnyValue (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_number_data(av: AnyValue) -> i64 {
    let Some(p) = cell_of(av, Tag::NumberWrapper) else {
        return f64::NAN.to_bits() as i64;
    };
    // SAFETY: a NumberWrapper cell holds its f64 at VALUE_OFF
    unsafe { p.add(VALUE_OFF).cast::<f64>().read() }.to_bits() as i64
}

/// 1 when a Boolean object's [[BooleanData]] is true, 0 when it is
/// false, -1 for any other value.
///
/// # Safety
/// `av` is a live AnyValue (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_boolean_data(av: AnyValue) -> i64 {
    let Some(p) = cell_of(av, Tag::BooleanWrapper) else {
        return -1;
    };
    // SAFETY: a BooleanWrapper cell holds its u8 at VALUE_OFF
    i64::from(unsafe { p.add(VALUE_OFF).read() } != 0)
}
