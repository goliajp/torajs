//! The %Proxy% constructor as a first-class value (§28.2.1).
//!
//! The value is one process-wide dynobj class object: its prototype
//! is %Function.prototype%, it is marked as a class constructor, and
//! it carries exactly three own properties — `length` (2), `name`
//! ("Proxy") and `revocable` — with no `prototype` property
//! (§28.2.2). `[[Construct]]` is registered in the constructor table
//! and forwards to `__torajs_proxy_create`.
//!
//! It is not minted through `__torajs_anyv_class_register`: that path
//! installs a locked `prototype`, and %Proxy% has none. The compiler
//! still reserves it a class tag, and the object is adopted into the
//! class registry under that tag so every reader that maps a class
//! object to its tag (name, native source form, printing) answers it.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU64, Ordering};

use torajs_rc::Tag;

use super::{
    __torajs_dynobj_alloc, __torajs_dynobj_define_plain, __torajs_str_alloc, __torajs_str_drop,
    ANY_HEAP, ANY_I64, CELL_SIZE, CLOSURE_BOXED_ENTRY_OFF, CLOSURE_FN_ADDR_OFF, CLOSURE_PROPS_OFF,
    REFLECT_ENTRY_FLAGS,
};
use crate::nanbox::VALUE_UNDEFINED;

unsafe extern "C" {
    fn __torajs_object_create_link_proto(obj: *mut c_void, proto: u64);
    fn __torajs_dynobj_mark_class_ctor(obj: *mut c_void);
    fn __torajs_class_adopt_intrinsic(tag: i64, cell: *const c_void);
}

/// not writable, not enumerable, configurable
const WEC_001: u64 = REFLECT_ENTRY_FLAGS;
/// writable, not enumerable, configurable
const WEC_101: u64 = WEC_001 | torajs_abi::dynobj::DEFINE_FLAG_WRITABLE;

/// %Function.prototype% in the builtin prototype table.
const FUNCTION_PROTO_TAG: i64 = 13;

// holds the allocation's own reference; every read hands out one more
static CELL: AtomicU64 = AtomicU64::new(0);
// the `revocable` cell, 0 until minted; it is rc-immortal, so the
// address names that function for the rest of the run
static REVOCABLE: AtomicU64 = AtomicU64::new(0);

/// One property on a dynobj, through the slot so a regrown block is
/// written back.
unsafe fn define(slot: &mut *mut c_void, key: &[u8], tag: u64, value: u64, flags: u64) {
    unsafe {
        let k = __torajs_str_alloc(key.as_ptr(), key.len() as i64);
        __torajs_dynobj_define_plain(slot, k as *mut c_void, tag, value, flags);
        __torajs_str_drop(k as *mut c_void);
    }
}

/// The `Proxy.revocable` function object: a static native closure
/// cell whose `name` / `length` are reflected entries.
unsafe fn mint_revocable() -> *mut u8 {
    unsafe {
        let layout = core::alloc::Layout::from_size_align(CELL_SIZE, 8).unwrap();
        let cell = std::alloc::alloc_zeroed(layout);
        *(cell as *mut u32) = 1;
        *(cell.add(4) as *mut u16) = Tag::Closure as u16;
        *(cell.add(6) as *mut u16) = torajs_abi::FLAG_STATIC_LITERAL
            | torajs_abi::FLAG_FN_NAME_DELETED
            | torajs_abi::FLAG_FN_LENGTH_DELETED;
        *(cell.add(CLOSURE_FN_ADDR_OFF) as *mut u64) =
            crate::method_value::native_entry as *const () as u64;
        *(cell.add(CLOSURE_BOXED_ENTRY_OFF) as *mut u64) = revocable_entry as *const () as u64;

        let props_slot = &mut *(cell.add(CLOSURE_PROPS_OFF) as *mut *mut c_void);
        *props_slot = __torajs_dynobj_alloc();
        define(props_slot, b"length", ANY_I64, 2, WEC_001);
        let name = __torajs_str_alloc(b"revocable".as_ptr(), 9);
        define(props_slot, b"name", ANY_HEAP, name as u64, WEC_001);
        REVOCABLE.store(cell as u64, Ordering::Relaxed);
        cell
    }
}

/// The [[InitialName]] (§20.2.3.5) of the native function this
/// module minted, `None` for every other cell. Reads one static
/// only, so asking links neither the mint nor the proxy kernel.
pub(crate) fn minted_fn_name(ptr: *const c_void) -> Option<&'static str> {
    let p = ptr as u64;
    (p != 0 && p == REVOCABLE.load(Ordering::Relaxed)).then_some("revocable")
}

/// `Proxy.revocable(target, handler)` called through the value.
unsafe extern "C" fn revocable_entry(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe {
        let a0 = if argc > 0 { *argv } else { VALUE_UNDEFINED };
        let a1 = if argc > 1 {
            *argv.add(1)
        } else {
            VALUE_UNDEFINED
        };
        super::__torajs_proxy_revocable(a0, a1)
    }
}

/// §28.2.1.1 `[[Construct]]`; a non-object argument leaves the
/// TypeError pending in `__torajs_proxy_create`.
unsafe extern "C" fn construct_entry(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe {
        let a0 = if argc > 0 { *argv } else { VALUE_UNDEFINED };
        let a1 = if argc > 1 {
            *argv.add(1)
        } else {
            VALUE_UNDEFINED
        };
        crate::proxy::__torajs_proxy_create(a0, a1)
    }
}

/// The %Proxy% constructor value, owned by the caller (+1). `tag` is
/// the class tag the compiler reserved for it; the first read adopts
/// the object into the class registry under it.
///
/// # Safety
/// The dynobj, string and prototype runtimes must be linked in.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_ctor_value(tag: i64) -> u64 {
    unsafe {
        let held = CELL.load(Ordering::Relaxed);
        if held != 0 {
            torajs_rc::__torajs_rc_inc(held as *mut c_void);
            return held;
        }
        let obj = __torajs_dynobj_alloc();
        // the proto link requires an object without properties yet
        __torajs_object_create_link_proto(
            obj,
            torajs_rc::builtin_proto::__torajs_get_builtin_prototype(FUNCTION_PROTO_TAG) as u64,
        );
        __torajs_dynobj_mark_class_ctor(obj);
        let mut slot = obj;
        define(&mut slot, b"length", ANY_I64, 2, WEC_001);
        let name = __torajs_str_alloc(b"Proxy".as_ptr(), 5);
        define(&mut slot, b"name", ANY_HEAP, name as u64, WEC_001);
        define(
            &mut slot,
            b"revocable",
            ANY_HEAP,
            mint_revocable() as u64,
            WEC_101,
        );
        crate::construct::__torajs_anyv_ctor_register(
            slot as u64,
            construct_entry as *const () as *mut c_void,
        );
        CELL.store(slot as u64, Ordering::Relaxed);
        __torajs_class_adopt_intrinsic(tag, slot);
        torajs_rc::__torajs_rc_inc(slot);
        slot as u64
    }
}
