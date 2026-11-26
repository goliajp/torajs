//! `__torajs_any_index_get` — `recv[idx]` where the receiver is an
//! `any` value (Any-dynamic-access RFC 20260704 S3).
//!
//! Dispatch tree (ES ordinary property access semantics):
//! - `null` / `undefined` receiver → catchable TypeError (ES §13.3.2
//!   RequireObjectCoercible), returns `undefined` after recording the
//!   pending throw (caller's `emit_throw_check` propagates).
//! - numeric / bool immediates → `undefined` (primitives have no
//!   own indexed properties).
//! - ShortStr — ASCII payloads answer inline (byte == code unit);
//!   non-ASCII payloads materialize to a heap Str and reuse the heap
//!   path so UTF-16 code-unit semantics match the typed tier.
//! - `Tag::Str` cell (Str or Substr view) →
//!   `__torajs_str_index_get` (torajs-str); NULL = OOB → `undefined`.
//! - `Tag::Arr` cell → `__torajs_arr_index_get` (torajs-arr,
//!   kind-aware: FLAG_ARR_ANY NaN-box slots or `ARR_KIND_*` raw
//!   slots recorded at the boxing boundary).
//! - `Tag::DynObj` (L3b #3, chunk 527) → the numeric key stringifies
//!   to its decimal form (`o[42]` ≡ `o["42"]` per ES §7.1.19
//!   ToPropertyKey) and probes own properties; an accessor entry's
//!   getter runs (getter-as-value). Absence answers `undefined`.
//! - any other heap tag → `undefined` (no such own property).

use core::ffi::c_void;

use crate::nanbox::{
    AnyValue, VALUE_UNDEFINED, as_void_ptr, is_bool, is_cell, is_double, is_int32, is_null,
    is_short_str, is_undefined,
};
use torajs_rc::Tag;

mod dec_key;
mod dynobj_read;
mod layout_mirrors;
mod string_read;

pub(crate) use dec_key::i64_dec;
pub(crate) use dynobj_read::dynobj_index_entry;
use dynobj_read::{
    bag_cell_index_get, dynobj_index_get, dynobj_index_own, family_proto_index_get, named_index_get,
};
pub(crate) use layout_mirrors::{
    INDEX_ANY_ACCESSOR_TAG, MIRROR_ARR_LEN_OFF, MIRROR_FLAG_SUBSTR_INLINE, MIRROR_STR_LEN_OFF,
    MIRROR_SUBSTR_LEN_OFF, utf16_units_of_utf8,
};
use string_read::{string_index_get, string_own_index};

/// Primitive-wrapper lazy expando dynobj slot (mirror of
/// `member_set`'s `MEMBER_SET_WRAPPER_PROPS_OFF`; wrapper layout is
/// `[header:8][value:8][props:8]`, RFC 20260716 刀 4/5).
const WRAPPER_PROPS_OFF: usize = torajs_abi::wrapper::PROPS_OFF;

unsafe extern "C" {
    /// torajs-buffer — §10.4.5.4 element read; out of range answers
    /// `undefined` and does not continue up the chain.
    fn __torajs_typedarray_index_get(recv: AnyValue, index: f64) -> AnyValue;
    /// torajs-buffer §23.2.4.4 — the view's length now, or -1 with a
    /// pending throw.
    fn __torajs_typedarray_validate(recv: AnyValue) -> i64;
    /// torajs-str — `s[idx]` (Str or Substr); NULL = OOB.
    fn __torajs_str_index_get(s: *mut u8, idx: i64) -> *mut u8;
    /// torajs-arr — kind-aware `arr[idx]`; returns a balanced
    /// AnyValue (+1 for cells).
    fn __torajs_arr_index_get(arr: *const c_void, idx: i64) -> u64;
    /// Universal NaN-box-safe heap dropper (torajs-value-drop).
    fn __torajs_value_drop_heap(p: *mut c_void);
    /// torajs-str — release a heap Str/Substr reference. Signature
    /// mirrors the crate-local test stub (`*mut c_void`).
    fn __torajs_str_drop(s: *mut c_void);
    /// torajs-throw — record a pending catchable TypeError; returns
    /// normally (caller's throw-check propagates).
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    /// torajs-str — heap Str constructor (rc=1), used to build the
    /// literal "length" probe key for DynObj receivers.
    fn __torajs_str_alloc(src: *const u8, len: i64) -> *mut u8;
    /// torajs-dynobj — own-key membership probe (disambiguates the
    /// (5, 0) absent answer from an own entry storing undefined).
    fn __torajs_dynobj_has(obj: *const c_void, key: *const c_void) -> i32;
    /// torajs-dynobj — own-property probe pair ((5, 0) = absent →
    /// undefined by construction).
    fn __torajs_dynobj_get_tag(obj: *const c_void, key: *const c_void) -> u64;
    fn __torajs_dynobj_get_value(obj: *const c_void, key: *const c_void) -> u64;
    /// torajs-dynobj — run an accessor entry's getter; the answer is
    /// an owned AnyValue per the boxed-value convention.
    fn __torajs_accessor_invoke_getter(pair: *const c_void, recv_anyv: u64) -> u64;
}

/// See module doc.
///
/// # Safety
/// Cell receivers must be valid heap pointers matching their header
/// tag layout.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_index_get(recv: AnyValue, idx: i64) -> AnyValue {
    // §6.1.7 — a property key is a String, so a Proxy sees `p[0]`
    // spelled `"0"` (RFC 20260823-proxy-substrate 刀 1).
    if crate::proxy::is_proxy(recv) {
        return unsafe { crate::proxy::get_index(recv, idx) };
    }
    if is_null(recv) || is_undefined(recv) {
        unsafe {
            __torajs_throw_type_error(c"cannot read properties of null or undefined".as_ptr());
        }
        return VALUE_UNDEFINED;
    }
    if is_short_str(recv) {
        return unsafe { string_index_get(recv, idx) };
    }
    if is_int32(recv) || is_double(recv) || is_bool(recv) {
        // §10.1.8.1 through the ToObject wrapper: the family
        // prototype's expando under the decimal spelling
        // (`Number.prototype[0] = v` then `(3)[0]`, rotation 646); a
        // getter there sees the primitive itself as `this`.
        return unsafe { named_index_get(recv, idx) };
    }
    if !is_cell(recv) {
        return VALUE_UNDEFINED;
    }
    let ptr = as_void_ptr(recv);
    let tag = unsafe { (ptr.cast::<u8>().add(4) as *const u16).read() };
    // RFC 20260716 刀 3 — primitive-wrapper view-through
    // (see `wrapper_view_through`). Number/Boolean fall to primitive
    // immediates (undefined for indexed access); StringWrapper hands
    // its inner Str cell to the Str arm below. An undefined answer
    // falls through to the `+16` lazy expando dynobj — §9.1.8
    // OrdinaryGet reaches own numeric keys `defineProperty` planted
    // past the inherent index face.
    if let Some(inner) = unsafe { crate::wrapper_view_through::resolve_inner_recv(ptr, tag) } {
        // Only a String wrapper has an inherent index face (§10.4.3,
        // non-configurable, ahead of the expando); the other wrappers'
        // inner primitive answers nothing of its own, and asking it
        // would reach the family prototype AHEAD of the wrapper's own
        // expando (rotation 646: `s[0] = "own"` then `s[0]` read the
        // prototype's entry).
        if tag == Tag::StringWrapper as u16 {
            let out = unsafe { string_own_index(inner, idx) };
            if out != VALUE_UNDEFINED {
                return out;
            }
        }
        let props =
            unsafe { (ptr.cast::<u8>().add(WRAPPER_PROPS_OFF) as *const u64).read() } as *mut u8;
        if !props.is_null()
            && let Some(own) = unsafe { dynobj_index_own(props as _, idx, props as _) }
        {
            return own;
        }
        // Own miss — the chain half: the wrapper-PROTOTYPE
        // singleton's expando face (`Boolean.prototype[1] = v`,
        // §10.1.8.1 step 3), which walks on to the
        // %Object.prototype% root itself. Ordering matters: the old
        // shape sent the expando dict straight into the chain-walking
        // read, reaching the root while skipping the wrapper
        // prototype between.
        // `<Wrapper>.prototype`'s expando — the Symbol wrapper's too
        // (`wrapper_proto_props` maps every wrapper tag to its row).
        let proto = crate::member_get_own::wrapper_proto_props(tag);
        if !proto.is_null() {
            return unsafe { dynobj_index_get(proto as _, idx, proto as _) };
        }
        return VALUE_UNDEFINED;
    }
    if tag == Tag::Str as u16 {
        return unsafe { string_index_get(recv, idx) };
    }
    // §10.4.5.4 — an integer-indexed exotic object. An index that
    // is out of range answers `undefined` WITHOUT walking the
    // prototype chain, which is the whole difference between this
    // and an object with numeric keys.
    if tag == Tag::TypedArray as u16 {
        return unsafe { __torajs_typedarray_index_get(recv, idx as f64) };
    }
    // §25.1 / §25.3 — ArrayBuffer and DataView are ordinary off
    // their index face (a DataView reaches its bytes only through the
    // §25.3.4 methods); both keep their expando bag at +32.
    if tag == Tag::ArrayBuffer as u16 || tag == Tag::DataView as u16 {
        return unsafe { bag_cell_index_get(recv, 32, idx) };
    }
    if tag == Tag::Arr as u16 {
        // §6.1.7 — an array index is below 2^32 - 1; "-1" or
        // "4294967295" names an ordinary property, found where a
        // string key's is (the props bag, then the chain's).
        if !(0..4_294_967_295).contains(&idx) {
            return unsafe { named_index_get(recv, idx) };
        }
        return unsafe { __torajs_arr_index_get(ptr, idx) };
    }
    if tag == Tag::DynObj as u16 {
        return unsafe { dynobj_index_get(ptr, idx, ptr) };
    }
    // 406-02 — a FUNCTION value's numeric-keyed read: a computed
    // static class field with a numeric key installs into the
    // closure's expando bag (`C[10]` is how it reads back), and a
    // re-parented function value inherits through its user
    // [[Prototype]] chain. A miss stays the ordinary undefined —
    // the builtin Function surface owns no numeric keys.
    if tag == Tag::Closure as u16 {
        let props = unsafe { crate::member_get_layout::closure_props(ptr) };
        if !props.is_null() {
            let out = unsafe { dynobj_index_get(props as _, idx, props as _) };
            if out != VALUE_UNDEFINED {
                return out;
            }
        }
        match unsafe { crate::member_get_own::closure_user_proto(ptr) } {
            Some(Some(parent)) => return unsafe { __torajs_any_index_get(parent, idx) },
            _ => return VALUE_UNDEFINED,
        }
    }
    // Chunk 744 — struct cell: ToPropertyKey the index and probe the
    // class layout (`{0:"a"} as any` boxes as an anon-struct whose
    // field NAME is the decimal spelling; pre-fix `e[0]` answered a
    // silent undefined).
    if tag == Tag::Obj as u16 {
        return unsafe { crate::index_any_struct::struct_index_get(ptr, idx) };
    }
    // Every remaining shape that keeps an ordinary own-property bag
    // answers a numeric read out of it, for the same reason the name
    // channel does: the key stringifies (§7.1.19) and the bag is
    // where an ordinary own property of that shape lives. Map / Set /
    // RegExp / Date / the iterator cells reach this arm; Arr,
    // TypedArray, ArrayBuffer, DataView, Str, DynObj, Closure and Obj
    // all returned above through their own element or layout faces.
    //
    // The write side asks `expando_props_off` the same question, so a
    // shape that grows a bag is admitted to both channels by the one
    // line in that table. Before this arm the two sides disagreed in
    // the worst direction: `m[0] = 1` stored into the bag and `m[0]`
    // read back undefined — a write that reports success and a read
    // that cannot see it.
    if let Some(props) = unsafe { crate::member_get_layout::expando_props(ptr, tag).as_ref() } {
        let bag = props as *const _ as *mut c_void;
        let out = unsafe { dynobj_index_get(bag, idx, bag) };
        if out != VALUE_UNDEFINED {
            return out;
        }
    }
    // A Symbol / BigInt cell used as a receiver (`Object(1n)[0]`):
    // the family prototype's expando under the decimal spelling —
    // §10.1.8.1's chain step, the walk an immediate takes above
    // (rotation 646, test262 `Array/fromAsync/asyncitems-symbol` /
    // `-bigint`).
    unsafe { family_proto_index_get(recv, idx) }
}
