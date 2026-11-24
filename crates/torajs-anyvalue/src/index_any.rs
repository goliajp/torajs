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
    AnyValue, VALUE_UNDEFINED, as_void_ptr, box_void_ptr, is_bool, is_cell, is_double, is_int32,
    is_null, is_short_str, is_undefined, short_str_bytes, short_str_len, try_box_short_str,
};
use crate::nanbox_ffi_materialize::materialize_short_str;
use torajs_rc::Tag;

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

/// §10.1.8.1 for a cell whose ordinary own properties live in a bag
/// at `props_off`: the bag's own entry, then the family prototype and
/// its chain. The cell is the receiver throughout, so a getter sees it
/// as `this` and the family prototype is not skipped.
pub(crate) unsafe fn bag_cell_index_get(recv: AnyValue, props_off: usize, idx: i64) -> AnyValue {
    let cell = as_void_ptr(recv);
    let props = unsafe { (cell.cast::<u8>().add(props_off) as *const u64).read() } as *mut c_void;
    if !props.is_null()
        && let Some(own) = unsafe { dynobj_index_own(props, idx, cell) }
    {
        return own;
    }
    unsafe { family_proto_index_get(recv, idx) }
}

/// The receiver's family prototype (`recv_proto_family` row space)
/// read under the decimal spelling of `idx`, with the receiver cell
/// as `this`; undefined for a family-less receiver.
unsafe fn family_proto_index_get(recv: AnyValue, idx: i64) -> AnyValue {
    let family = crate::method_value::family::recv_proto_family(recv);
    if family < 0 {
        return VALUE_UNDEFINED;
    }
    let proto = unsafe { torajs_rc::builtin_proto::__torajs_get_builtin_prototype(family) };
    if proto.is_null() {
        return VALUE_UNDEFINED;
    }
    unsafe { dynobj_index_get(proto, idx, as_void_ptr(recv)) }
}

/// Stack decimal formatter for the ToPropertyKey stringification
/// (in-house — metal-level crates take no external deps). Fills the
/// 20-byte buffer backward; answers `(start, len)` into it. 20 bytes
/// covers i64::MIN (`-9223372036854775808`).
pub(crate) fn i64_dec(buf: &mut [u8; 20], v: i64) -> (usize, usize) {
    let neg = v < 0;
    // Two's-complement magnitude — safe for i64::MIN.
    let mut m = (v as i128).unsigned_abs() as u64;
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (m % 10) as u8;
        m /= 10;
        if m == 0 {
            break;
        }
    }
    if neg {
        i -= 1;
        buf[i] = b'-';
    }
    (i, buf.len() - i)
}

/// `Tag::DynObj` get arm — decimal-stringify the key and probe own
/// properties (same borrow-then-own shape as the `"length"` probe
/// below); an accessor entry's getter answers its owned result. An
/// own miss continues per §10.1.8.1 OrdinaryGet step 3 (RFC 20260721
/// G2d): the user [[Prototype]] chain first (dynobj parents, the
/// member_get knife-2 shape), then the %Object.prototype% singleton
/// digit-key face — which is how test262 installs inherited index
/// props for the array-like generics. `recv` is the [[Get]] receiver a
/// getter sees as `this`; it is `obj` unless the walk starts at a bag
/// or prototype on behalf of another cell.
unsafe fn dynobj_index_get(obj: *mut c_void, idx: i64, recv: *mut c_void) -> AnyValue {
    let mut buf = [0u8; 20];
    let (start, len) = i64_dec(&mut buf, idx);
    unsafe {
        let key = __torajs_str_alloc(buf[start..].as_ptr(), len as i64);
        let mut host = obj as *const c_void;
        let r = loop {
            if let Some(v) = dynobj_index_entry(host, key as *const c_void, recv) {
                break v;
            }
            // Walk to the parent; a null-proto host ends the chain,
            // an implicit-chain root falls to %Object.prototype%.
            // A non-dynobj parent (`Object.create(arr)`, a constructor
            // whose `prototype` is an array) answers through its own
            // inherent face and chain — the whole [[Get]] of the rest of
            // the walk, which is what §10.1.8.1 step 3 asks for.
            match crate::member_get_own::user_proto_cell(host) {
                Some(parent)
                    if (parent as *const u8).add(4).cast::<u16>().read() == Tag::DynObj as u16 =>
                {
                    host = parent as *const c_void;
                }
                Some(parent) => break __torajs_any_index_get(parent, idx),
                None => {
                    let flags = host.cast::<u8>().add(6).cast::<u16>().read();
                    if flags & crate::member_get_own::DYNOBJ_HDR_FLAG_NULL_PROTO != 0 {
                        break VALUE_UNDEFINED;
                    }
                    let proto = torajs_rc::builtin_proto::__torajs_get_builtin_prototype(
                        torajs_rc::builtin_proto::OBJECT_PROTO_TAG as i64,
                    );
                    if proto.is_null() || core::ptr::eq(proto.cast(), host) {
                        break VALUE_UNDEFINED;
                    }
                    break dynobj_index_entry(proto as *const c_void, key as *const c_void, recv)
                        .unwrap_or(VALUE_UNDEFINED);
                }
            }
        };
        __torajs_str_drop(key as *mut c_void);
        r
    }
}

/// Own-only digit-key probe over one dynobj host (key minted here) —
/// the wrapper expando read, which must NOT walk a chain of its own:
/// the dict is storage, not a spec object, and the receiver's real
/// chain (wrapper prototype → %Object.prototype%) is the caller's
/// next step. `recv` is the receiver a getter sees as `this`.
unsafe fn dynobj_index_own(obj: *mut c_void, idx: i64, recv: *mut c_void) -> Option<AnyValue> {
    let mut buf = [0u8; 20];
    let (start, len) = i64_dec(&mut buf, idx);
    unsafe {
        let key = __torajs_str_alloc(buf[start..].as_ptr(), len as i64);
        let r = dynobj_index_entry(obj as *const c_void, key as *const c_void, recv);
        __torajs_str_drop(key as *mut c_void);
        r
    }
}

/// One-host own probe for the digit key: `None` = truly absent (the
/// has probe disambiguates an own entry STORING undefined, which
/// shadows the chain per the own-undefined-shadow family). Accessor
/// entries invoke with the ORIGINAL receiver per §10.1.8.1 [[Get]].
pub(crate) unsafe fn dynobj_index_entry(
    host: *const c_void,
    key: *const c_void,
    recv: *mut c_void,
) -> Option<AnyValue> {
    unsafe {
        let dtag = __torajs_dynobj_get_tag(host, key);
        if dtag == INDEX_ANY_ACCESSOR_TAG {
            let dval = __torajs_dynobj_get_value(host, key);
            return Some(__torajs_accessor_invoke_getter(
                dval as *const c_void,
                crate::nanbox_encode::__torajs_anyv_box_from_pair(4, recv as i64),
            ));
        }
        if dtag == 5 && __torajs_dynobj_has(host, key) == 0 {
            return None;
        }
        let dval = __torajs_dynobj_get_value(host, key);
        // The probe pair is a borrow — the returned box owns its own
        // reference.
        crate::payload_rc_inc(dtag as i64, dval as i64);
        Some(crate::nanbox_encode::__torajs_anyv_box_from_pair(
            dtag as i64,
            dval as i64,
        ))
    }
}

/// `recv[idx]` through the decimal spelling of `idx`, by the probe a
/// string key takes.
unsafe fn named_index_get(recv: AnyValue, idx: i64) -> AnyValue {
    let mut buf = [0u8; 20];
    let (start, len) = i64_dec(&mut buf, idx);
    unsafe {
        let key = __torajs_str_alloc(buf[start..].as_ptr(), len as i64);
        let out = crate::index_any_keyed::probe_key_cell(recv, key as *const c_void);
        __torajs_str_drop(key as *mut c_void);
        out
    }
}

/// A string receiver's [[Get]] at an integer key: the code unit when
/// the key is below the length, otherwise the property the key names
/// — no own property of the String exotic object (§10.4.3.5
/// StringGetOwnProperty answers only the indices below the length),
/// so §10.1.8.1 goes on to %String.prototype%'s digit key, whose
/// getter sees the string itself as `this`.
unsafe fn string_index_get(recv: AnyValue, idx: i64) -> AnyValue {
    let own = unsafe { string_own_index(recv, idx) };
    if own != VALUE_UNDEFINED {
        return own;
    }
    unsafe { named_index_get(recv, idx) }
}

/// The code unit at `idx` of a short string or a Str cell, as a
/// one-unit string; `undefined` past either end.
unsafe fn string_own_index(recv: AnyValue, idx: i64) -> AnyValue {
    if !is_short_str(recv) {
        return unsafe { index_str_cell(as_void_ptr(recv) as *mut u8, idx) };
    }
    let len = short_str_len(recv) as usize;
    let bytes = short_str_bytes(recv);
    let payload = &bytes[..len];
    if payload.iter().all(|b| *b < 0x80) {
        // ASCII: byte index == UTF-16 code-unit index.
        if idx < 0 || idx as usize >= len {
            return VALUE_UNDEFINED;
        }
        return try_box_short_str(&payload[idx as usize..idx as usize + 1])
            .unwrap_or(VALUE_UNDEFINED);
    }
    // Non-ASCII payload: materialize to a heap Str and reuse the
    // heap path so code-unit semantics match the typed tier. The
    // returned Substr holds its own parent reference, so the
    // temporary parent drops safely right after.
    unsafe {
        let parent = materialize_short_str(recv);
        let out = index_str_cell(parent, idx);
        __torajs_str_drop(parent as *mut c_void);
        out
    }
}

/// Shared `Tag::Str` arm — `str_index_get` returns a fresh rc=1
/// Substr (ownership transfers into the box) or NULL for OOB.
unsafe fn index_str_cell(s: *mut u8, idx: i64) -> AnyValue {
    unsafe {
        let sub = __torajs_str_index_get(s, idx);
        if sub.is_null() {
            VALUE_UNDEFINED
        } else {
            box_void_ptr(sub as *mut c_void)
        }
    }
}

// Layout mirrors for the length fast paths (kept inline per the
// one-constant-per-crate convention, same as torajs-arr's ANY_HEAP):
// torajs-arr `ARR_LEN_OFF` / torajs-str `STR_LEN_OFF` (u32 code
// units) / torajs-str `SUBSTR_LEN_OFF` (u64 code units) /
// `FLAG_SUBSTR_INLINE` (HeapHeader flags bit 0).
pub(crate) const MIRROR_ARR_LEN_OFF: usize = torajs_abi::arr::ARR_LEN_OFF;
// Accessor-entry sentinel in the dynobj probe's tag channel — mirror
// of torajs-core `ssa_lower_accessor.rs::ANY_ACCESSOR_TAG`.
pub(crate) const INDEX_ANY_ACCESSOR_TAG: u64 = torajs_abi::ANY_ACCESSOR_TAG;
pub(crate) const MIRROR_STR_LEN_OFF: usize = torajs_abi::str::STR_LEN_OFF;
pub(crate) const MIRROR_SUBSTR_LEN_OFF: usize = torajs_abi::str::SUBSTR_LEN_OFF;
pub(crate) const MIRROR_FLAG_SUBSTR_INLINE: u16 = torajs_abi::str::FLAG_SUBSTR_INLINE;

/// Count UTF-16 code units of a UTF-8 byte payload (≤ 5 bytes for a
/// ShortStr, so a simple lead-byte walk suffices; 4-byte sequences
/// decode to astral cps = 2 units).
pub(crate) fn utf16_units_of_utf8(payload: &[u8]) -> i64 {
    let mut units = 0i64;
    let mut i = 0usize;
    while i < payload.len() {
        let b = payload[i];
        let (adv, u) = if b < 0x80 {
            (1, 1)
        } else if b < 0xE0 {
            (2, 1)
        } else if b < 0xF0 {
            (3, 1)
        } else {
            (4, 2)
        };
        i += adv;
        units += u;
    }
    units
}
