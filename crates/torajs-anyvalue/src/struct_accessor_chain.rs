//! A struct accessor reached through ANOTHER receiver's prototype
//! chain — `Object.create(new C()).g` and `Object.create(new C()).g = v`.
//!
//! §10.1.8.1 OrdinaryGet and §10.1.9.2 OrdinarySet find the accessor
//! on the struct and call its getter / setter with the ORIGINAL
//! receiver as `this`; the receiver grows no own property. The struct
//! lane in `struct_probe` only knows how to invoke an accessor on the
//! struct it was resolved from, and its class bodies read `this` at
//! that class's field offsets — sound for the class's own instances,
//! a misread for a dynobj. A foreign receiver therefore rides the
//! accessor row's `__cmany_` twin, recv-first, which reads `this`
//! through GetV (the guard the reified accessor faces already apply).

use core::ffi::c_void;

use torajs_rc::Tag;

use crate::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr, is_cell};
use crate::struct_probe::{KIND_GETTER, KIND_SETTER, StructAccessor, resolve};

unsafe extern "C" {
    fn __torajs_struct_layout_lookup(class_tag: u32) -> *const c_void;
    /// torajs-structmeta — the accessor row's `__cmany_` twin.
    fn __torajs_struct_accessor_twin_find(
        layout: *const c_void,
        name: *const u8,
        name_len: u32,
        kind: u8,
    ) -> *const c_void;
    /// torajs-structmeta — the row's flags word, for
    /// [`METHOD_FLAG_THIS_FREE`].
    fn __torajs_struct_accessor_method_find_flags(
        layout: *const c_void,
        name: *const u8,
        name_len: u32,
        kind: u8,
        out_flags: *mut u32,
    ) -> *const c_void;
    fn __torajs_dynobj_has(obj: *const c_void, key: *const c_void) -> i32;
}

/// `class_tag` u32 offset inside a `Tag::Obj` instance.
const OBJ_CLASS_TAG_OFF: usize = torajs_abi::obj::CLASS_TAG_OFF;

/// MethodMeta flags bit 0 — mirror of torajs-structmeta
/// `METHOD_FLAG_THIS_FREE`: the compiler proved the mono body never
/// reads its receiver.
const METHOD_FLAG_THIS_FREE: u32 = 1;

/// Chain-walk depth guard (the set walk's simulated-slot mirror).
const MAX_DEPTH: usize = 64;

/// The [[Get]] of a struct accessor inherited by `recv` — `None` when
/// `recv` is not a receiver that inherits one for `key` (the caller
/// keeps its own answer, also when the accessor's body cannot run
/// against `recv` — see [`invoke`]). A set-only accessor answers
/// `undefined` (§10.1.8.1 step 7). The result is owned.
///
/// # Safety
/// `recv` is a live cell receiver; `key` is a live Str cell.
pub(crate) unsafe fn chain_get(recv: AnyValue, key: *const c_void) -> Option<AnyValue> {
    unsafe {
        let holder = chain_holder(as_void_ptr(recv), key)?;
        get_on(holder, key, recv)
    }
}

/// `target.[[Get]](key, receiver)` (§28.1.6 Reflect.get) when the
/// accessor that answers is a struct's — the target's own or one up
/// its chain — run against `receiver`. `None` when no struct accessor
/// answers `key` on `target` (the caller keeps its own answer).
///
/// # Safety
/// `target` / `receiver` are AnyValues; `key` is a live Str or Symbol
/// key cell.
pub(crate) unsafe fn get_with_receiver(
    target: AnyValue,
    key: *const c_void,
    receiver: AnyValue,
) -> Option<AnyValue> {
    unsafe {
        if !is_cell(target) || cell_tag(key as *mut c_void) != Tag::Str as u16 {
            return None;
        }
        let ptr = as_void_ptr(target);
        let holder = if cell_tag(ptr) == Tag::Obj as u16
            && crate::struct_probe::struct_accessor_key(ptr, key)
        {
            ptr
        } else {
            chain_holder(ptr, key)?
        };
        get_on(holder, key, receiver)
    }
}

/// The getter half of `holder`'s accessor run against `recv`; a
/// set-only accessor answers `undefined`; `None` when the getter
/// cannot run against `recv` ([`invoke`]). Owned.
///
/// # Safety
/// `holder` is a live `Tag::Obj` cell carrying the accessor; `key` a
/// live Str cell.
unsafe fn get_on(holder: *mut c_void, key: *const c_void, recv: AnyValue) -> Option<AnyValue> {
    unsafe {
        let k = torajs_rc::str_wtf8::StrWtf8::of(key);
        let prop = k.as_bytes();
        match resolve(holder, prop, KIND_GETTER) {
            Some(acc) => invoke(holder, prop, KIND_GETTER, acc, recv, &[]),
            None => Some(VALUE_UNDEFINED),
        }
    }
}

/// One link of the §10.1.9.2 set walk that is a struct: `Some(true)`
/// when its setter ran with `recv` as `this` and `value` (BORROWED)
/// as the argument, `Some(false)` for a getter-only accessor (the
/// caller refuses), `None` when the struct carries no live accessor
/// for `key` or its setter cannot run against `recv` ([`invoke`]).
///
/// # Safety
/// `cell` is a live heap cell; `recv` a live receiver; `key` a live
/// Str cell; `value` a valid AnyValue.
pub(crate) unsafe fn link_set(
    cell: *mut c_void,
    recv: AnyValue,
    key: *const c_void,
    value: AnyValue,
) -> Option<bool> {
    unsafe {
        if cell_tag(cell) != Tag::Obj as u16
            || crate::member_get_layout::obj_user_proto_raised(cell)
        {
            return None;
        }
        let k = torajs_rc::str_wtf8::StrWtf8::of(key);
        let prop = k.as_bytes();
        if let Some(acc) = resolve(cell, prop, KIND_SETTER) {
            let out = invoke(cell, prop, KIND_SETTER, acc, recv, &[value])?;
            crate::nanbox_ffi::__torajs_anyv_rc_dec(out);
            return Some(true);
        }
        resolve(cell, prop, KIND_GETTER).map(|_| false)
    }
}

/// The struct on `ptr`'s chain whose accessor answers `key`: the first
/// link that owns `key` at all, and only when that owner is a struct
/// accessor. A dynobj receiver and a re-parented struct are the two
/// receivers whose chain can reach a struct; every other receiver,
/// and a chain that leaves the shapes modeled here, answers `None`.
///
/// # Safety
/// `ptr` is a live heap cell; `key` a live Str cell.
unsafe fn chain_holder(ptr: *mut c_void, key: *const c_void) -> Option<*mut c_void> {
    unsafe {
        let t = cell_tag(ptr);
        let inherits = t == Tag::DynObj as u16
            || (t == Tag::Obj as u16 && crate::member_get_layout::obj_user_proto_raised(ptr));
        if !inherits {
            return None;
        }
        let mut level = crate::member_set_proto_root::chain_parent(ptr as u64);
        let mut depth = 0usize;
        while let Some(cell) = level {
            depth += 1;
            if depth > MAX_DEPTH {
                return None;
            }
            let link = cell as *mut c_void;
            let lt = cell_tag(link);
            if lt == Tag::Obj as u16 {
                if crate::struct_probe::struct_accessor_key(link, key) {
                    return Some(link);
                }
                if crate::struct_probe::struct_field_pair(link, key).is_some()
                    || crate::struct_probe::expando_own_has(link, key)
                {
                    return None;
                }
            } else if lt != Tag::DynObj as u16 || __torajs_dynobj_has(link, key) != 0 {
                return None;
            }
            level = crate::member_set_proto_root::chain_parent(cell);
        }
        None
    }
}

/// Invoke one resolved half of `holder`'s accessor with `recv` as
/// `this`. An instance of the holder's own class takes the mono body
/// with itself in the env slot; any other receiver takes the twin
/// recv-first. A body with no twin runs against the holder only when
/// the compiler proved it never reads `this`: a twin is also dropped
/// for a body with a static call the twin cannot re-spell
/// (`mint_generic_twin`), and that body reads `this` at the holder's
/// class offsets. Such a receiver answers `None`, a recorded boundary
/// the caller's own path keeps.
///
/// An object literal's accessor body types `this` as the literal's
/// own struct. One marked `FLAG_CLOSURE_ANY_RECEIVER` runs under any
/// receiver: it is this-free, or its boxed entry hands a receiver of
/// another layout to its receiver-polymorphic twin. An unmarked one
/// (no twin could be cut) has an entry that copies a dynobj into a
/// fresh struct and passes any other cell or a primitive through to
/// be read at struct offsets, so only a fitting receiver runs it; any
/// other answers `None`.
///
/// A recv-first twin adapter drops its env argument, so the holder in
/// that slot here (where `struct_probe` passes the receiver) is only a
/// filler; the receiver reaches the body through argv[0].
///
/// # Safety
/// `holder` is the live `Tag::Obj` cell `acc` was resolved from;
/// `recv` a live receiver; `argv` holds borrowed AnyValues.
unsafe fn invoke(
    holder: *mut c_void,
    prop: &[u8],
    kind: u8,
    acc: StructAccessor,
    recv: AnyValue,
    argv: &[AnyValue],
) -> Option<AnyValue> {
    unsafe {
        let argc = argv.len() as i64;
        match acc {
            StructAccessor::Closure(env) => {
                let flags = env.cast::<u8>().add(6).cast::<u16>().read();
                if flags & torajs_rc::FLAG_CLOSURE_ANY_RECEIVER == 0
                    && crate::arg_struct_coerce::__torajs_anyv_struct_fits(
                        recv,
                        obj_class_tag(holder),
                        core::ptr::null(),
                    ) == 0
                {
                    return None;
                }
                let entry = crate::method_call_closure_dispatch::boxed_entry_of(env.cast::<u8>());
                if entry == 0 {
                    return Some(VALUE_UNDEFINED);
                }
                Some(
                    crate::method_call_closure_dispatch::invoke_boxed_recv_first(
                        env,
                        entry,
                        recv,
                        argv.as_ptr(),
                        argc,
                    ),
                )
            }
            StructAccessor::Adapter(adapter) => {
                let class_tag = obj_class_tag(holder);
                let recv_ptr = as_void_ptr(recv);
                if is_cell(recv)
                    && cell_tag(recv_ptr) == Tag::Obj as u16
                    && obj_class_tag(recv_ptr) == class_tag
                {
                    return Some(crate::method_call::invoke_boxed(
                        recv_ptr,
                        adapter as u64,
                        argv.as_ptr(),
                        argc,
                    ));
                }
                let layout = __torajs_struct_layout_lookup(class_tag);
                let twin = __torajs_struct_accessor_twin_find(
                    layout,
                    prop.as_ptr(),
                    prop.len() as u32,
                    kind,
                );
                if twin.is_null() {
                    let mut flags: u32 = 0;
                    __torajs_struct_accessor_method_find_flags(
                        layout,
                        prop.as_ptr(),
                        prop.len() as u32,
                        kind,
                        &mut flags,
                    );
                    if flags & METHOD_FLAG_THIS_FREE == 0 {
                        return None;
                    }
                    return Some(crate::method_call::invoke_boxed(
                        holder,
                        adapter as u64,
                        argv.as_ptr(),
                        argc,
                    ));
                }
                Some(
                    crate::method_call_closure_dispatch::invoke_boxed_recv_first(
                        holder,
                        twin as u64,
                        recv,
                        argv.as_ptr(),
                        argc,
                    ),
                )
            }
            StructAccessor::TwinAdapter(adapter) => Some(
                crate::method_call_closure_dispatch::invoke_boxed_recv_first(
                    holder,
                    adapter as u64,
                    recv,
                    argv.as_ptr(),
                    argc,
                ),
            ),
        }
    }
}

/// # Safety
/// `ptr` is a live heap cell.
unsafe fn cell_tag(ptr: *mut c_void) -> u16 {
    unsafe { ptr.cast::<u8>().add(4).cast::<u16>().read() }
}

/// # Safety
/// `ptr` is a live `Tag::Obj` cell.
unsafe fn obj_class_tag(ptr: *mut c_void) -> u32 {
    unsafe { ptr.cast::<u8>().add(OBJ_CLASS_TAG_OFF).cast::<u32>().read() }
}
