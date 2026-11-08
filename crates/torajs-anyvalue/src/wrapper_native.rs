//! When a primitive wrapper's ToPrimitive is its own payload.
//!
//! §7.1.1 ToPrimitive over a Number / String / Boolean object is a
//! lookup: `@@toPrimitive`, then `valueOf` / `toString`, each resolved
//! through the object's own entries, its prototype and
//! %Object.prototype%. While none of those has been written, the
//! lookup can only land on the builtin methods, and those answer the
//! wrapped [[NumberData]] / [[StringData]] / [[BooleanData]] — so the
//! coercions may read the payload directly. Any own entry, a subclass
//! instance, or a write to one of those prototypes sends the coercion
//! through the full OrdinaryToPrimitive instead.

use core::ffi::c_void;

use torajs_rc::builtin_proto::{
    BOOLEAN_PROTO_TAG, NUMBER_PROTO_TAG, OBJECT_PROTO_TAG, STRING_PROTO_TAG, singletons_touched,
};
use torajs_rc::{FLAG_SUBCLASSED, Tag};

/// Header tag of a Number / String / Boolean object — the three are
/// consecutive, so the test is one range compare.
#[inline]
pub(crate) fn is_wrapper_tag(t: u16) -> bool {
    (Tag::NumberWrapper as u16..=Tag::BooleanWrapper as u16).contains(&t)
}

/// Every prototype a wrapper's lookup can walk, as one singleton bit
/// set. Sharing the set across the three wrappers keeps the test at a
/// single load; a write to a sibling's prototype only costs the full
/// lookup, never a wrong answer.
const WALKED: u64 = (1 << NUMBER_PROTO_TAG)
    | (1 << STRING_PROTO_TAG)
    | (1 << BOOLEAN_PROTO_TAG)
    | (1 << OBJECT_PROTO_TAG);

/// Whether ToPrimitive over the wrapper `cell` (either hint) can only
/// reach the builtin valueOf / toString of its prototype, which is
/// what lets a coercion read the payload in place of the lookup.
///
/// # Safety
/// `cell` is a live Number / String / Boolean wrapper cell.
#[inline]
pub(crate) unsafe fn wrapper_converts_natively(cell: *const c_void) -> bool {
    let p = cell.cast::<u8>();
    // the lazy own-entry table stays NULL until the first own write
    let props = unsafe {
        p.add(torajs_abi::wrapper::PROPS_OFF)
            .cast::<*const c_void>()
            .read()
    };
    let flags = unsafe { p.add(6).cast::<u16>().read() };
    props.is_null() && flags & FLAG_SUBCLASSED == 0 && !singletons_touched(WALKED)
}
