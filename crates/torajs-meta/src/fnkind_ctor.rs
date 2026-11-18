//! The constructors of the three non-plain function kinds —
//! `%GeneratorFunction%` (§27.3.1), `%AsyncGeneratorFunction%`
//! (§27.4.1) and `%AsyncFunction%` (§27.7.1) — and the property
//! writes their prototype objects share.
//!
//! None of the three is a global binding; a program reaches one only
//! through a function of its kind (`constructor`, or the
//! `constructor` of its [[Prototype]]). Each is minted once, with
//! the trio or pair of its kind (`genfn` / `asyncfn`), as an immortal
//! `Tag::Closure` cell whose expando bag holds its own properties:
//!
//! - `length` 1, `name`                 {W:0, E:0, C:1} §27.3.2 / §27.4.2 / §27.7.2
//! - `prototype` → the kind's prototype {W:0, E:0, C:0} §27.3.2.1 / §27.4.2.1 / §27.7.2.1
//! - [[Prototype]] → %Function%         (internal PROTO_SLOT_KEY entry)
//!
//! The cell carries no `name` / `length` of its own besides the bag
//! entries (both deleted-face bits are set), so a `delete` of either
//! leaves nothing behind. It is a constructor (`FLAG_FN_PROTO`), whose
//! `prototype` is the bag entry, so `instanceof` reads it the way it
//! reads any function's. Calling or constructing one is dynamic code:
//! both entries go to the HostEnsureCanCompileStrings point
//! (`__torajs_dynamic_code`), the same one `Function(...)` reaches.
//!
//! The `constructor` a bare function value reads (a declaration
//! named directly) also resolves here: [`__torajs_fnprops_ctor_value`].

use core::ffi::c_void;

use crate::reflect::{PROTO_SLOT_ATTRS, PROTO_SLOT_KEY, alloc_str_key};

unsafe extern "C" {
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_str_drop(s: *mut u8);
    fn __torajs_dynobj_alloc() -> *mut c_void;
    fn __torajs_dynobj_define_plain(
        obj_slot: *mut *mut c_void,
        key: *const u8,
        tag: u64,
        value: u64,
        flags_byte: u64,
    );
    fn __torajs_get_builtin_prototype(tag: i64) -> *mut c_void;
    /// torajs-anyvalue — the interned builtin constructor cell of a
    /// proto tag, boxed (immortal; no rc traffic).
    fn __torajs_builtin_ctor_value(proto_tag: i64) -> u64;
    fn __torajs_symbol_well_known(idx: i64) -> *mut c_void;
    /// torajs-anyvalue — §20.2.1.1.1's steps up to the refusal to
    /// compile a source string (`kind` 1: a dynamic function).
    fn __torajs_dynamic_code(kind: i64, argv: *const u64, argc: i64) -> u64;
}

const ANY_I64: u64 = 2;
pub(crate) const ANY_HEAP: u64 = 4;

/// `layout.rs` DEFINE_* mirrors (flags-byte ABI): value-present +
/// all-three-attrs-present, with the attr bits themselves cleared
/// except as noted.
pub(crate) const PRESENT_ALL_VALUE: u64 = (1 << 3) | (1 << 4) | (1 << 5) | (1 << 6);
pub(crate) const FLAG_CONFIGURABLE: u64 = 1 << 2;
/// {writable:false, enumerable:false, configurable:true}
pub(crate) const ATTRS_WEC_001: u64 = PRESENT_ALL_VALUE | FLAG_CONFIGURABLE;
/// {writable:false, enumerable:false, configurable:false}
const ATTRS_WEC_000: u64 = PRESENT_ALL_VALUE;

/// Builtin-proto slot of %Function.prototype%, which is also the
/// interned %Function% constructor's tag.
pub(crate) const FUNCTION_PROTO_TAG: i64 = 13;

/// Index of `Symbol.toStringTag` in torajs-str's alphabetical
/// well-known table (proto_tostringtag_install's constant).
const WK_TO_STRING_TAG: i64 = 13;

/// An own data entry holding a heap cell. The define consumes one rc
/// of the value; these objects are immortal, so the extra inc keeps
/// their circular graph alive by design (builtin_proto's leaked
/// singletons have the same posture).
pub(crate) unsafe fn define_heap(obj: *mut c_void, key: &[u8], value: *mut c_void, flags: u64) {
    let mut slot = obj;
    let k = unsafe { alloc_str_key(key) };
    unsafe { __torajs_rc_inc(value) };
    unsafe { __torajs_dynobj_define_plain(&mut slot, k, ANY_HEAP, value as u64, flags) };
    unsafe { __torajs_str_drop(k) };
}

/// The internal [[Prototype]] link of `obj` to `parent`.
pub(crate) unsafe fn define_parent(obj: *mut c_void, parent: *mut c_void) {
    if parent.is_null() {
        return;
    }
    unsafe { define_heap(obj, PROTO_SLOT_KEY, parent, PROTO_SLOT_ATTRS) };
    unsafe { crate::reflect::mark_proto_link(obj) };
}

/// [[Prototype]] → %Function.prototype%: every function-kind
/// prototype object is an ordinary object under it (§27.3.3 /
/// §27.4.3 / §27.7.3).
pub(crate) unsafe fn define_function_proto_parent(obj: *mut c_void) {
    let func_proto = unsafe { __torajs_get_builtin_prototype(FUNCTION_PROTO_TAG) };
    unsafe { define_parent(obj, func_proto) };
}

/// An own `[@@toStringTag]` data entry {W:0, E:0, C:1} holding `tag`.
pub(crate) unsafe fn define_to_string_tag(obj: *mut c_void, tag: &[u8]) {
    let sym = unsafe { __torajs_symbol_well_known(WK_TO_STRING_TAG) };
    if sym.is_null() {
        return;
    }
    let value = unsafe { alloc_str_key(tag) };
    let mut slot = obj;
    unsafe {
        __torajs_dynobj_define_plain(
            &mut slot,
            sym as *const u8,
            ANY_HEAP,
            value as u64,
            ATTRS_WEC_001,
        )
    };
}

/// `__torajs_dynamic_code`'s `kind` for CreateDynamicFunction.
const KIND_FUNCTION: i64 = 1;

unsafe extern "C" fn call_entry(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { __torajs_dynamic_code(KIND_FUNCTION, argv, argc) }
}

unsafe extern "C" fn native_entry() -> u64 {
    unsafe { __torajs_dynamic_code(KIND_FUNCTION, core::ptr::null(), 0) };
    0
}

/// Mint the constructor named `name` whose `prototype` is `proto`.
///
/// # Safety
/// `proto` is a live dynobj; called once per kind, under its lock.
pub(crate) unsafe fn mint_ctor(name: &[u8], proto: *mut c_void) -> *mut c_void {
    use torajs_abi::closure::{BOXED_ENTRY_OFF, CAPTURES_OFF, FN_ADDR_OFF, PROPS_OFF};
    let bag = unsafe { __torajs_dynobj_alloc() };
    let name_str = unsafe { alloc_str_key(name) };
    let mut slot = bag;
    let k = unsafe { alloc_str_key(b"length") };
    unsafe { __torajs_dynobj_define_plain(&mut slot, k, ANY_I64, 1, ATTRS_WEC_001) };
    unsafe { __torajs_str_drop(k) };
    let k = unsafe { alloc_str_key(b"name") };
    unsafe { __torajs_dynobj_define_plain(&mut slot, k, ANY_HEAP, name_str as u64, ATTRS_WEC_001) };
    unsafe { __torajs_str_drop(k) };
    unsafe { define_heap(bag, b"prototype", proto, ATTRS_WEC_000) };
    let function = unsafe { __torajs_builtin_ctor_value(FUNCTION_PROTO_TAG) } as *mut c_void;
    unsafe { define_parent(bag, function) };
    // SAFETY: a fresh zeroed allocation shaped like the interned
    // builtin constructor cells (one capture word), every field
    // the runtime reads written below.
    unsafe {
        let layout = core::alloc::Layout::from_size_align(CAPTURES_OFF + 8, 8).unwrap();
        let cell = std::alloc::alloc_zeroed(layout);
        *(cell as *mut u32) = 1;
        *(cell.add(4) as *mut u16) = torajs_abi::Tag::Closure as u16;
        *(cell.add(6) as *mut u16) = torajs_abi::FLAG_STATIC_LITERAL
            | torajs_abi::FLAG_FN_NAME_DELETED
            | torajs_abi::FLAG_FN_LENGTH_DELETED
            | torajs_abi::FLAG_FN_PROTO;
        *(cell.add(FN_ADDR_OFF) as *mut u64) = native_entry as *const () as u64;
        *(cell.add(PROPS_OFF) as *mut u64) = bag as u64;
        *(cell.add(BOXED_ENTRY_OFF) as *mut u64) = call_entry as *const () as u64;
        // the initial name §20.2.3.5 prints, whatever `name` holds later
        __torajs_rc_inc(name_str.cast());
        *(cell.add(CAPTURES_OFF) as *mut u64) = name_str as u64;
        cell.cast()
    }
}

/// `f.constructor` on a bare function value: an own entry in its props
/// bag, else `fallback`, the constructor of the function's kind the
/// compiler read beside the call (%AsyncFunction%,
/// %GeneratorFunction% or %AsyncGeneratorFunction%), or %Function%
/// when `fallback` is 0 — a plain function's read calls no
/// constructor-value entry of its own. Borrowed, like the bag read;
/// the constructors are immortal.
///
/// # Safety
/// `fn_ptr` is only hashed, never dereferenced. `key` is a live Str
/// cell. A cell previously bound through
/// [`crate::fnprops::__torajs_fnprops_bind_cell`] is still live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fnprops_ctor_value(
    fn_ptr: *mut c_void,
    key: *const c_void,
    fallback: u64,
) -> u64 {
    use crate::reflect::{__torajs_dynobj_get_tag, __torajs_dynobj_get_value};
    let dynobj = crate::fnprops::lookup_bag(fn_ptr);
    if !dynobj.is_null() {
        let tag = unsafe { __torajs_dynobj_get_tag(dynobj, key as *const u8) };
        if tag != torajs_abi::AnySlotTag::Undef as u64 {
            let value = unsafe { __torajs_dynobj_get_value(dynobj, key as *const u8) };
            return crate::reflect::box_pair_imm(tag as i64, value as i64);
        }
    }
    if fallback == 0 {
        return unsafe { __torajs_builtin_ctor_value(FUNCTION_PROTO_TAG) };
    }
    fallback
}

/// The initial name of a constructor [`mint_ctor`] made — its Str
/// cell, borrowed (immortal) — or null for every other closure cell.
/// Function.prototype.toString prints it (§20.2.3.5).
///
/// # Safety
/// `cell` is a live `Tag::Closure` cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fnkind_ctor_name(cell: *const c_void) -> *const u8 {
    use torajs_abi::closure::{BOXED_ENTRY_OFF, CAPTURES_OFF};
    let entry = unsafe { *(cell.cast::<u8>().add(BOXED_ENTRY_OFF) as *const u64) };
    if entry != call_entry as *const () as u64 {
        return core::ptr::null();
    }
    unsafe { *(cell.cast::<u8>().add(CAPTURES_OFF) as *const *const u8) }
}
