//! An array whose [[Prototype]] a program replaced
//! (`Object.setPrototypeOf(arr, p)`, `Reflect.setPrototypeOf`, the
//! `__proto__` setter).
//!
//! The link lives in the array's props bag as the dynobj `\0proto`
//! entry, the carrier a function value uses; an explicit null is the
//! bag's null-proto bit. Every reader asks [`user_proto`] first on its
//! absent-element exit, which costs a NULL test on the props slot for
//! an array without a bag and one header-bit test for a bag that never
//! held a link.
//!
//! The two chain legs that walk a user parent (an element read and an
//! element presence probe) reach the generic any-world [[Get]] and
//! HasProperty, and a direct reference from the readers would link
//! that world into every program with a hole read or an array callback
//! method. The readers call them through [`LEGS`] instead, which only
//! [`__torajs_arr_user_proto_bag`] fills: a bag carries a link only
//! after that entry ran, so the legs are installed whenever a reader
//! can see one, and a program that never re-parents an array links
//! neither the legs nor what they call.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};

use torajs_abi::dynobj::{DYNOBJ_HDR_FLAG_NULL_PROTO, DYNOBJ_HDR_FLAG_PROTO_LINK};

unsafe extern "C" {
    /// torajs-anyvalue — borrowed user-[[Prototype]] cell of a dynobj
    /// (NULL = no link / null-proto).
    fn __torajs_dynobj_user_proto(dynobj: *const c_void) -> *mut c_void;
    /// torajs-anyvalue — `target.[[Get]](key, receiver)`, owned answer.
    fn __torajs_any_member_get_with_receiver(target: u64, key: *const c_void, receiver: u64)
    -> u64;
    /// torajs-anyvalue — §7.3.11 HasProperty on any receiver.
    fn __torajs_any_has_property(recv: u64, key: *const c_void) -> i64;
    fn __torajs_str_drop(s: *mut c_void);
    /// torajs-str — canonical decimal spelling, owned Str.
    fn __torajs_i64_to_str(n: i64) -> *mut u8;
}

/// The chain legs along a user parent.
struct Legs {
    index_get: unsafe fn(*const c_void, i64, *const c_void) -> u64,
    index_has: unsafe fn(*const c_void, u64) -> i64,
    key_get: unsafe fn(*const c_void, *const c_void, *const c_void) -> u64,
}

static LINKED_LEGS: Legs = Legs {
    index_get: user_proto_index_get,
    index_has: user_proto_index_has,
    key_get: user_proto_key_get,
};

/// The legs, once an array has been re-parented. The dangling start is
/// never read (a reader reaches the slot only on a linked bag, and the
/// re-parent fills it before linking one); it is non-zero so the slot
/// sits in a section the linker strips per symbol, where a zero one
/// would land in zerofill, which a live member keeps whole.
static LEGS: AtomicPtr<Legs> = AtomicPtr::new(core::ptr::NonNull::dangling().as_ptr());

/// `parent.[[Get]](ToString(idx), recv)` along a [`UserProto::Linked`]
/// bag — owned answer.
///
/// # Safety
/// `recv` is a live `Tag::Arr` heap pointer; `bag` its props bag, a
/// [`UserProto::Linked`] one.
pub(crate) unsafe fn linked_index_get(recv: *const c_void, idx: i64, bag: *const c_void) -> u64 {
    unsafe { ((*LEGS.load(Ordering::Relaxed)).index_get)(recv, idx, bag) }
}

/// `HasProperty(parent, ToString(idx))` along a [`UserProto::Linked`]
/// bag.
///
/// # Safety
/// `bag` is a re-parented array's props bag, a [`UserProto::Linked`]
/// one.
pub(crate) unsafe fn linked_index_has(bag: *const c_void, idx: u64) -> bool {
    unsafe { ((*LEGS.load(Ordering::Relaxed)).index_has)(bag, idx) != 0 }
}

/// `arr.[[Get]](key)` past a miss on the array's own expandos, for an
/// array that left its builtin chain: true with the owned answer in
/// `*out`, false when the builtin chain answers instead.
///
/// # Safety
/// `arr` is a live `Tag::Arr` heap pointer; `key` a live key cell;
/// `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_user_proto_key_get(
    arr: *const c_void,
    key: *const c_void,
    out: *mut u64,
) -> bool {
    unsafe {
        let v = match user_proto(arr) {
            UserProto::Builtin => return false,
            UserProto::Null => crate::index_any::undef(),
            UserProto::Linked(bag) => ((*LEGS.load(Ordering::Relaxed)).key_get)(arr, key, bag),
        };
        out.write(v);
        true
    }
}

/// Which chain an array's absent element continues on.
pub(crate) enum UserProto {
    /// never re-parented: the builtin chain
    Builtin,
    /// re-parented to null: the chain ends at the array
    Null,
    /// re-parented to an object: the props bag holding the link
    Linked(*const c_void),
}

/// Read the link of [`UserProto`] off the bag's header bits alone: a
/// bag carries the link entry exactly while its link bit is set and its
/// null-proto bit is clear (a re-link to null deletes the entry and
/// sets the null-proto bit, a re-link to an object clears that bit and
/// writes the entry), so the entry lookup is left to the seams.
///
/// # Safety
/// `arr` is a live `Tag::Arr` heap pointer.
pub(crate) unsafe fn user_proto(arr: *const c_void) -> UserProto {
    unsafe {
        let props = *(arr.cast::<u8>().add(crate::layout::ARR_PROPS_OFF) as *const *const c_void);
        if props.is_null() {
            return UserProto::Builtin;
        }
        let flags = (props.cast::<u8>().add(6) as *const u16).read();
        if flags & DYNOBJ_HDR_FLAG_NULL_PROTO != 0 {
            return UserProto::Null;
        }
        if flags & DYNOBJ_HDR_FLAG_PROTO_LINK == 0 {
            return UserProto::Builtin;
        }
        UserProto::Linked(props)
    }
}

/// The bag a re-parent writes the link into, allocated on first use,
/// and the one entry the re-parent takes, so it installs the chain
/// legs a linked bag's readers call.
///
/// # Safety
/// `arr` is a live `Tag::Arr` heap pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_user_proto_bag(arr: *mut c_void) -> *mut c_void {
    // opaque to the optimizer: a store it can see is the global's only
    // value, which folds the readers' load into direct calls and links
    // the legs back into every reader
    let legs = core::hint::black_box(core::ptr::from_ref(&LINKED_LEGS).cast_mut());
    LEGS.store(legs, Ordering::Relaxed);
    // a hole read past this array may no longer answer undefined off
    // the builtin chain alone
    torajs_rc::builtin_proto::proto_index_keys::raise_proto_index_keys();
    unsafe { *crate::exotic_seam::__torajs_arr_props_attach(arr) }
}

/// `parent.[[Get]](ToString(idx), recv)` for the parent `bag` links
/// to — owned answer.
///
/// # Safety
/// `recv` is a live `Tag::Arr` heap pointer; `bag` its props bag, a
/// [`UserProto::Linked`] one.
unsafe fn user_proto_index_get(recv: *const c_void, idx: i64, bag: *const c_void) -> u64 {
    unsafe {
        let parent = __torajs_dynobj_user_proto(bag);
        // a negative idx names a property too ("-1")
        let key = __torajs_i64_to_str(idx);
        let r =
            __torajs_any_member_get_with_receiver(parent as u64, key as *const c_void, recv as u64);
        __torajs_str_drop(key as *mut c_void);
        r
    }
}

/// `parent.[[Get]](key, recv)` for the parent `bag` links to — owned
/// answer.
///
/// # Safety
/// `recv` is a live `Tag::Arr` heap pointer; `key` a live key cell;
/// `bag` its props bag, a [`UserProto::Linked`] one.
unsafe fn user_proto_key_get(recv: *const c_void, key: *const c_void, bag: *const c_void) -> u64 {
    unsafe {
        let parent = __torajs_dynobj_user_proto(bag);
        __torajs_any_member_get_with_receiver(parent as u64, key, recv as u64)
    }
}

/// `HasProperty(parent, ToString(idx))` for the parent `bag` links to.
///
/// # Safety
/// `bag` is a re-parented array's props bag, a [`UserProto::Linked`]
/// one.
unsafe fn user_proto_index_has(bag: *const c_void, idx: u64) -> i64 {
    unsafe {
        let parent = __torajs_dynobj_user_proto(bag);
        let key = crate::define::mint_index_key(idx);
        let r = __torajs_any_has_property(parent as u64, key as *const c_void);
        __torajs_str_drop(key as *mut c_void);
        r
    }
}
