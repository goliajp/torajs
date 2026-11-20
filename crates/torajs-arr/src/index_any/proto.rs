//! The prototype leg of an any-receiver element read that found no own
//! property.

use core::ffi::c_void;

use torajs_rc::HeapHeader;

use super::{__torajs_arr_index_get, undef};
use crate::layout::ARR_LEN_OFF;
use crate::user_proto::UserProto;

unsafe extern "C" {
    /// Cross-tier — the builtin-prototype singleton registry
    /// (torajs-rc/-core; link-time-resolved, `method_any_search`'s
    /// established pattern). Tag 2 = Array.prototype.
    fn __torajs_get_builtin_prototype(tag: i64) -> *mut c_void;
    /// Cross-tier — torajs-anyvalue %Object.prototype% digit-key
    /// probe, the chain tail of [`__torajs_arr_proto_index_get`].
    fn __torajs_object_proto_index_get(recv: *const c_void, idx: i64) -> u64;
}

/// Prototype digit-key probe for an element read that found no own
/// property (RFC 20260721 刀 5 G3) — §10.1.8.1 OrdinaryGet step 3.
///
/// The Array.prototype leg reads the tag-2 singleton's OWN element
/// face (`Array.prototype[1] = v` GROWS its element storage — see
/// `method_support_proto`'s length note): an accessor index runs its
/// getter against the ORIGINAL receiver, a hole falls through, and a
/// plain in-bounds slot answers through the kind-aware read (which
/// cannot re-enter this probe — its probe exits only fire on OOB /
/// hole). The %Object.prototype% tail lives in torajs-anyvalue.
/// `recv == singleton` (reading Array.prototype's own OOB index)
/// skips straight to the tail — no self-probe. A re-parented array
/// asks its own parent instead (`crate::user_proto`).
///
/// # Safety
/// `recv` is a live `Tag::Arr` heap pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_proto_index_get(recv: *const c_void, idx: i64) -> u64 {
    unsafe {
        match crate::user_proto::user_proto(recv) {
            UserProto::Builtin => {}
            UserProto::Null => return undef(),
            UserProto::Linked(bag) => {
                return crate::user_proto::linked_index_get(recv, idx, bag);
            }
        }
        // a negative index spells a key such as "-1", which the flag
        // does not watch
        if idx >= 0 && torajs_rc::builtin_proto::proto_index_keys::proto_index_keys_absent() {
            return undef();
        }
        let ap = __torajs_get_builtin_prototype(2);
        if !ap.is_null() && !core::ptr::eq(ap as *const c_void, recv) && idx >= 0 {
            let len = *((ap as *const u8).add(ARR_LEN_OFF) as *const u64);
            if (idx as u64) < len {
                let hdr = &*(ap as *const HeapHeader);
                if hdr.flags & torajs_rc::FLAG_ARR_EXOTIC_INDEX != 0 {
                    let pair = crate::define_accessor::__torajs_arr_index_accessor(
                        ap as *const c_void,
                        idx as u64,
                    );
                    if !pair.is_null() {
                        return crate::define_accessor::read_via_getter(pair, recv);
                    }
                }
                // a hole of the prototype array, shadow or slot, continues
                // to Object.prototype with the original receiver; reading it
                // through the prototype array would hand its own getters the
                // prototype as `this`
                if crate::define::__torajs_arr_index_flags(ap as *const c_void, idx as u64)
                    & crate::define::F_HOLE
                    != 0
                {
                    return __torajs_object_proto_index_get(recv, idx);
                }
                return __torajs_arr_index_get(ap as *const c_void, idx);
            }
        }
        __torajs_object_proto_index_get(recv, idx)
    }
}

/// Whether a hole of `arr` reads `undefined` without the walk above:
/// `arr` is no subclass instance (whose own chain the walk does not see
/// either) and the builtin chain holds no index property. The leaf an
/// `any[]` element read's hole arm calls; it reads the flags and three
/// runtime words, writes nothing and runs no user code.
///
/// # Safety
/// `arr` is a live `Tag::Arr` heap pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_hole_is_undefined(arr: *const c_void) -> i64 {
    let flags = unsafe { (*(arr as *const HeapHeader)).flags };
    let subclassed = flags & torajs_rc::FLAG_SUBCLASSED != 0;
    i64::from(!subclassed && torajs_rc::builtin_proto::proto_index_keys::proto_index_keys_absent())
}
