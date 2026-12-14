//! `__torajs_any_length_get` / `__torajs_any_size_get` — `recv.length`
//! and `recv.size` where the receiver is an `any` value (RFC 20260704
//! S4 / C4-2), plus the closure-length walk they share. Carved out of
//! `index_any.rs` (file-size HARD RULE) — the element get/set half
//! stays there; this sibling owns the special-prop getters, the
//! `name_get.rs` dual.
//!
//! Both getters follow the OWNED return protocol: the returned box
//! holds its own reference (fresh i64 boxes are immediates; DynObj
//! probe pairs take `payload_rc_inc` before boxing), the caller's
//! ownership ledger (chunk 717 `owned_member_reads`) drops it.

use core::ffi::c_void;

use crate::index_any::{
    MIRROR_ARR_LEN_OFF, MIRROR_FLAG_SUBSTR_INLINE, MIRROR_STR_LEN_OFF, MIRROR_SUBSTR_LEN_OFF,
    utf16_units_of_utf8,
};
use crate::nanbox::{
    AnyValue, VALUE_UNDEFINED, as_void_ptr, is_cell, is_null, is_short_str, is_undefined,
    short_str_bytes, short_str_len,
};
use torajs_rc::Tag;

unsafe extern "C" {
    /// torajs-buffer — §23.2.3.18 `get %TypedArray%.prototype.length`.
    fn __torajs_typedarray_length(recv: AnyValue) -> i64;
    /// torajs-fnname — registry walk (chunk 716); NULL = miss. The
    /// `.length` arm reads the arity out param off a fn-decl entry.
    fn __torajs_fn_name_lookup(fn_addr: u64, out_len: *mut u32, out_arity: *mut u32) -> *const u8;
    /// torajs-dynobj — run an accessor entry's getter (owned answer).
    fn __torajs_accessor_invoke_getter(pair: *const c_void, recv_anyv: u64) -> u64;
    /// torajs-throw — pending-throw flag (1 = a throw is recorded).
    fn __torajs_throw_check() -> i64;
    /// torajs-str — release a heap Str/Substr reference.
    fn __torajs_str_drop(s: *mut c_void);
    /// torajs-throw — record a pending catchable TypeError; returns
    /// normally (caller's throw-check propagates).
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    /// torajs-str — heap Str constructor (rc=1), used to build the
    /// literal "length" / "size" probe keys for DynObj receivers.
    fn __torajs_str_alloc(src: *const u8, len: i64) -> *mut u8;
    /// torajs-dynobj — own-entry existence (disambiguates a stored
    /// undefined from absent; the G9d chain walk keys off absent).
    fn __torajs_dynobj_has(obj: *const c_void, key: *const c_void) -> i32;
    /// torajs-dynobj — own-property probe pair ((5, 0) = absent →
    /// undefined by construction).
    fn __torajs_dynobj_get_tag(obj: *const c_void, key: *const c_void) -> u64;
    fn __torajs_dynobj_get_value(obj: *const c_void, key: *const c_void) -> u64;
    /// torajs-collections — live entry count (tombstones excluded);
    /// Set storage shares the Map runtime.
    fn __torajs_map_size(p: *const c_void) -> i64;
}

/// Accessor-entry sentinel in the dynobj probe's tag channel —
/// mirror of `method_call_dynobj.rs::ANY_ACCESSOR_TAG`.
const ANY_ACCESSOR_TAG: u64 = torajs_abi::ANY_ACCESSOR_TAG;

/// Resolve a DynObj own-property probe pair to an owned boxed value,
/// running an accessor entry's getter (§9.1.8 — observable; a pending
/// throw answers `undefined` and the caller's throw-check propagates).
/// A data pair takes `payload_rc_inc` before boxing — both arms answer
/// OWNED (RFC 20260713-accessor-void-kind blade 2; pre-fix the
/// `.length` / `.size` special-prop reads boxed the raw accessor pair
/// as data: the getter never ran). `pub(crate)`: `name_get.rs`'s
/// closure expando shadow shares it for the same accessor face.
///
/// `key` is the probed key, live for the call. The accessor arm used
/// to invoke the AccessorPair directly and take no key at all, which
/// made it a half of `__torajs_any_accessor_get`: that function's
/// OTHER half — a struct accessor, which has no pair cell and is
/// addressed by key, the value channel answering zero on purpose —
/// was unreachable from every caller here. `JSON.stringify(o, ["b"])`
/// is where it showed: the property list walk asks this and got
/// undefined for an accessor the plain walk serializes.
pub(crate) unsafe fn box_probe_pair(
    dtag: u64,
    dval: u64,
    recv: AnyValue,
    key: *const c_void,
) -> AnyValue {
    unsafe {
        if dtag == ANY_ACCESSOR_TAG {
            let got = crate::struct_probe::__torajs_any_accessor_get(recv, key, dval);
            if __torajs_throw_check() != 0 {
                return VALUE_UNDEFINED;
            }
            return got;
        }
        crate::payload_rc_inc(dtag as i64, dval as i64);
        crate::nanbox_encode::__torajs_anyv_box_from_pair(dtag as i64, dval as i64)
    }
}

/// `recv.length` where the receiver is an `any` value
/// (RFC 20260704 S4).
///
/// - `null` / `undefined` → catchable TypeError.
/// - strings (ShortStr / Str / Substr) → UTF-16 code-unit count.
/// - `Tag::Arr` → element count.
/// - `Tag::DynObj` → own-property probe for the literal key
///   `"length"` (a user `{ length: 5 }` answers 5; absence answers
///   `undefined`).
/// - other primitives / heap tags → `undefined` (no such property).
///
/// # Safety
/// Cell receivers must be valid heap pointers matching their header
/// An arguments object whose `length` was written or deleted keeps the
/// property in its props bag (§10.4.4: an ordinary data property;
/// torajs-arr `arguments_length.rs` state 2 / 3) — the bag entry answers,
/// not the element count. `None` when the bag holds no `length`.
#[cold]
unsafe fn arguments_written_length(ptr: *mut c_void, recv: AnyValue) -> Option<AnyValue> {
    unsafe {
        let props = *(ptr.cast::<u8>().add(24) as *const *const c_void);
        if props.is_null() {
            return None;
        }
        let key = __torajs_str_alloc(c"length".as_ptr() as *const u8, 6);
        let out = if __torajs_dynobj_has(props, key as *const c_void) != 0 {
            let dtag = __torajs_dynobj_get_tag(props, key as *const c_void);
            let dval = __torajs_dynobj_get_value(props, key as *const c_void);
            Some(box_probe_pair(dtag, dval, recv, key as *const c_void))
        } else {
            None
        };
        __torajs_str_drop(key as *mut c_void);
        out
    }
}

/// tag layout.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_length_get(recv: AnyValue) -> AnyValue {
    // §10.5.8 — `.length` is an ordinary [[Get]] on a Proxy, not a
    // shape question (RFC 20260823-proxy-substrate 刀 1).
    if crate::proxy::is_proxy(recv) {
        return unsafe { crate::proxy::get_named(recv, b"length") };
    }
    if is_null(recv) || is_undefined(recv) {
        unsafe {
            __torajs_throw_type_error(c"cannot read properties of null or undefined".as_ptr());
        }
        return VALUE_UNDEFINED;
    }
    if is_short_str(recv) {
        let len = short_str_len(recv) as usize;
        let bytes = short_str_bytes(recv);
        let payload = &bytes[..len];
        let units = if payload.iter().all(|b| *b < 0x80) {
            len as i64
        } else {
            utf16_units_of_utf8(payload)
        };
        return crate::nanbox_encode::__torajs_anyv_box_i64(units);
    }
    if !is_cell(recv) {
        // A number / boolean immediate: its family prototype's expando
        // `length` (rotation 646 — `Number.prototype.length = 2` read
        // undefined through the static spelling while `o[k]` found it).
        return unsafe {
            crate::len_get_expando::family_proto_length_probe(
                crate::method_value::family::recv_proto_family(recv),
                recv,
            )
        }
        .unwrap_or(VALUE_UNDEFINED);
    }
    let ptr = as_void_ptr(recv);
    unsafe {
        let tag = (ptr.cast::<u8>().add(4) as *const u16).read();
        // RFC 20260716 刀 3 — primitive-wrapper view-through
        // (see `wrapper_view_through`). Number/Boolean consult their
        // own expando `length` first (刀 9 G2c — `obj.length = 2` on
        // `new Boolean(false)` is an own data property, §10.1.8.1
        // own-before-proto), then fall to primitive immediates
        // (undefined for `.length`); StringWrapper's inherent
        // non-writable length wins over any expando — its inner Str
        // cell routes to the Str arm below.
        if crate::member_get::is_wrapper_tag(tag) && tag != Tag::StringWrapper as u16 {
            if let Some(v) = crate::len_get_expando::props_length_probe(
                crate::member_get::wrapper_props(ptr),
                recv,
            ) {
                return v;
            }
            // Then the <Wrapper>.prototype expando — §10.1.8.1's chain
            // step, ahead of the primitive fall-through.
            if let Some(v) = crate::len_get_expando::props_length_probe(
                crate::member_get_own::wrapper_proto_props(tag),
                recv,
            ) {
                return v;
            }
        }
        if let Some(inner) = crate::wrapper_view_through::resolve_inner_recv(ptr, tag) {
            return __torajs_any_length_get(inner);
        }
        // §23.2.3.18 — re-derived every read, because a
        // length-tracking view has no stored length at all. An OWN
        // expando `length` (a define lands there) answers first —
        // §10.1.8.1 own-before-proto, the wrapper-arm shape above;
        // same probe for an ArrayBuffer, which then falls through
        // (no inherent length).
        if tag == Tag::TypedArray as u16 || tag == Tag::ArrayBuffer as u16 {
            if let Some(v) = crate::len_get_expando::props_length_probe(
                crate::member_get_layout::buffer_props(ptr, tag),
                recv,
            ) {
                return v;
            }
            if tag == Tag::TypedArray as u16 {
                return crate::nanbox_encode::__torajs_anyv_box_i64(__torajs_typedarray_length(
                    recv,
                ));
            }
        }
        if tag == Tag::Arr as u16 {
            let flags = (ptr.cast::<u8>().add(6) as *const u16).read();
            if torajs_rc::arr_flags_are_arguments(flags)
                && let Some(v) = arguments_written_length(ptr, recv)
            {
                return v;
            }
            let n = *(ptr.cast::<u8>().add(MIRROR_ARR_LEN_OFF) as *const u64);
            return crate::nanbox_encode::__torajs_anyv_box_i64(n as i64);
        }
        if tag == Tag::Str as u16 {
            let flags = (ptr.cast::<u8>().add(6) as *const u16).read();
            let n = if flags & MIRROR_FLAG_SUBSTR_INLINE != 0 {
                *(ptr.cast::<u8>().add(MIRROR_SUBSTR_LEN_OFF) as *const u64) as i64
            } else {
                *(ptr.cast::<u8>().add(MIRROR_STR_LEN_OFF) as *const u32) as i64
            };
            return crate::nanbox_encode::__torajs_anyv_box_i64(n);
        }
        if tag == Tag::DynObj as u16 {
            return crate::len_get_expando::dynobj_length(ptr, recv);
        }
        if tag == Tag::Obj as u16 {
            // Struct cell (an inline object literal's anon struct, or
            // a class instance) — the member_get chunk-744 struct arm
            // specialized to `.length`: own field probe first, then
            // the +24 expando dict, then undefined. Pre-fix this tag
            // fell through to the tail undefined, so String.raw's
            // array-like walk counted an inline `{length: n, …}` raw
            // as 0.
            // `struct_own_named` walks field, accessor and expando in
            // the order the general struct arm does. The accessor step
            // is what this arm was missing: `{get length() {…}}.length`
            // read undefined while `o["length"]` answered.
            // a miss is the ordinary walk of the chain (`name_get`'s twin)
            if let Some(v) = crate::struct_probe::struct_own_named(ptr, recv, b"length") {
                return v;
            }
            return crate::member_get_receiver::get_named(recv, b"length");
        }
        if tag == Tag::Closure as u16 {
            return closure_length_arm(ptr, recv).unwrap_or(VALUE_UNDEFINED);
        }
        // Every other cell (a Symbol / BigInt used as a receiver, a
        // Map, a Date …): the family prototype's expando `length`.
        crate::len_get_expando::family_proto_length_probe(
            crate::method_value::family::recv_proto_family(recv),
            recv,
        )
        .unwrap_or(VALUE_UNDEFINED)
    }
}

/// The `Tag::Closure` arm of [`__torajs_any_length_get`] — split out
/// at the file's function size limit. `None` = nothing answered and
/// the caller's tail undefined stands.
///
/// # Safety
/// `ptr` is a live `Tag::Closure` cell and `recv` its boxed form.
unsafe fn closure_length_arm(ptr: *mut c_void, recv: AnyValue) -> Option<AnyValue> {
    unsafe {
        // §10.1.6.3 — a define/write that landed in the expando
        // is a REDEFINED own `length` and shadows every virtual
        // source below: the tombstone recreate (chunk C), the
        // reflection-surface cells (RFC 20260721 刀 2), and a
        // `defineProperty(f, "length", …)` data or accessor form
        // (pre-fix the registry arity answered first and the
        // define was invisible — the rotation-347 recorded
        // silent-wrong). Present-undefined answers undefined
        // (the wrapper arm's `has` form).
        let props = crate::member_get::closure_props(ptr);
        if !props.is_null() {
            let key = __torajs_str_alloc(c"length".as_ptr() as *const u8, 6);
            let dtag = __torajs_dynobj_get_tag(props, key as *const c_void);
            let dval = __torajs_dynobj_get_value(props, key as *const c_void);
            let present = dtag != 5 || __torajs_dynobj_has(props, key as *const c_void) != 0;
            if present {
                let v = box_probe_pair(dtag, dval, recv, key as *const c_void);
                __torajs_str_drop(key as *mut c_void);
                return Some(v);
            }
            __torajs_str_drop(key as *mut c_void);
        }
        // a deleted virtual `length` continues along [[Prototype]]
        if crate::member_get::header_flag(ptr, torajs_rc::FLAG_FN_LENGTH_DELETED) {
            return Some(crate::fn_meta_inherited::inherited_meta(ptr, true));
        }
        // chunk 715 — a reified builtin method cell answers its
        // ES-spec arity; chunk 716 — an ordinary closure walks
        // the fn-addr registry (the entry's former pad slot now
        // carries the fn-decl arity); chunk 719 — a bound cell
        // answers `max(0, targetLength - boundArgc)` recursively
        // (ES §20.2.3.2 BoundFunctionCreate). A registry miss
        // (arrow / anon closures never register) stays undefined
        // — the binding-context NamedEvaluation face is a
        // recorded follow-up, and a bound-of-unregistered target
        // inherits the undefined (recorded edge; ES would answer
        // 0 via the has-length fallback).
        if let Some(l) = closure_length_of(ptr) {
            // An integral length boxes as one; a bound function over
            // an infinite `length` keeps the double.
            return Some(
                if l.is_finite() && l.fract() == 0.0 && l.abs() < 9.007_199_254_740_992e15 {
                    crate::nanbox_encode::__torajs_anyv_box_i64(l as i64)
                } else {
                    crate::nanbox_encode::__torajs_anyv_box_f64(l)
                },
            );
        }
        // %Function.prototype% is a Closure cell (§20.2.3) and
        // registers no fn-decl arity, so the walk above finds
        // nothing — its own virtual `length` 0 comes from the
        // builtin-prototype meta face, the same one the dynobj
        // arm above consults.
        let key = __torajs_str_alloc(c"length".as_ptr() as *const u8, 6);
        let meta =
            crate::method_support_proto_meta::builtin_proto_own_meta(ptr, key as *const c_void);
        __torajs_str_drop(key as *mut c_void);
        if let Some((mtag, mval)) = meta {
            return Some(crate::nanbox_encode::__torajs_anyv_box_from_pair(
                mtag as i64,
                mval as i64,
            ));
        }
        None
    }
}

/// `.length` on a Closure-typed receiver in the TYPED lane: the
/// runtime answer when there is one, `fallback` — the compile-time
/// arity — when there is not.
///
/// The typed lane used to fold to that arity outright, which made a
/// function's `.length` say two different things about one cell:
/// `Object.defineProperty(f, "length", {value: 9})` moved the `any`
/// spelling and left `f.length` on the declared count. `.name` was
/// taken off its static approximation for the same reason (chunk
/// 798); this is its twin, and it keeps the fallback because the
/// fn-addr registry has no row for an arrow or an anonymous closure
/// — where the arity IS the answer the registry would have given.
///
/// A redefine to a NON-number is a recorded edge: the typed lane's
/// `.length` is a Number and cannot carry one.
///
/// # Safety
/// `recv` is a live boxed Closure receiver.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_closure_length_or(recv: AnyValue, fallback: i64) -> i64 {
    let v = unsafe { __torajs_any_length_get(recv) };
    if crate::nanbox::is_int32(v) {
        return crate::nanbox::as_int32(v) as i64;
    }
    if crate::nanbox::is_double(v) {
        return crate::nanbox::as_double(v) as i64;
    }
    fallback
}

/// `.length` metadata read for external consumers — torajs-meta's
/// gOPD Closure arm (RFC 20260711-closure-reflection chunk B) builds
/// the virtual `length` descriptor from this. `-1` = no metadata
/// (the descriptor stays undefined, mirroring the `.length` read).
///
/// # Safety
/// `ptr` is a live `Tag::Closure` cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_closure_length(ptr: *mut c_void) -> i64 {
    // A non-finite length has no i64 spelling, and this face's only
    // "absent" answer is -1 — so an infinite bound length reads as no
    // metadata here rather than as a wrong finite number (recorded
    // boundary; the `any`-lane read above carries the double).
    unsafe { closure_length_of(ptr) }
        .filter(|l| l.is_finite() && l.abs() < i64::MAX as f64)
        .map(|l| l as i64)
        .unwrap_or(-1)
}

/// §20.2.3.2 steps 5-6 — the target's contribution to a bound
/// function's length: `HasOwnProperty(Target, "length")` first (absent
/// means 0), then `Get`, then only a Number counts, then
/// ToIntegerOrInfinity.
///
/// The target's registry ARITY answers none of that. `Object
/// .defineProperty(f, "length", {value: 4.5})` makes the bound length
/// 4, `{value: Infinity}` makes it infinite, and a length past int32
/// survives — three things the arity cannot express, and every one of
/// them is what the step is reading for.
///
/// # Safety
/// `target` is a live closure-shaped cell pointer.
pub(crate) unsafe fn bound_target_length(target: u64) -> f64 {
    unsafe {
        let recv = crate::nanbox_encode::__torajs_anyv_box_from_pair(4, target as i64);
        // Step 5 is HasOwnProperty, not [[Get]]: an inherited `length`
        // (a deleted own one continues along [[Prototype]]) leaves L
        // at 0. A Proxy answers through its getOwnPropertyDescriptor
        // trap, whose abrupt completion stops the step.
        let key = __torajs_str_alloc(c"length".as_ptr() as *const u8, 6);
        let own = crate::prop_has::__torajs_any_own_prop_has(recv, key as *const c_void);
        __torajs_str_drop(key as *mut c_void);
        if own == 0 || __torajs_throw_check() != 0 {
            return 0.0;
        }
        let got = __torajs_any_length_get(recv);
        let n = if crate::nanbox::is_int32(got) {
            Some(crate::nanbox::as_int32(got) as f64)
        } else if crate::nanbox::is_double(got) {
            Some(crate::nanbox::as_double(got))
        } else {
            // Not a Number (an absent `length`, a string, an object):
            // step 5's false branch and step 6.b's guard both leave L
            // at 0.
            None
        };
        crate::nanbox_ffi::__torajs_anyv_rc_dec(got);
        match n {
            None => 0.0,
            Some(v) if v.is_nan() => 0.0,
            Some(v) if v.is_infinite() => v,
            Some(v) => v.trunc(),
        }
    }
}

/// ES `length` of a closure-tagged cell: method-cell arity, bound
/// cell (recursive over its target, partial args subtract), or the
/// fn-addr registry's fn-decl arity. `None` = no metadata (arrow /
/// anon closures off the registry).
///
/// # Safety
/// `ptr` is a live `Tag::Closure` cell.
unsafe fn closure_length_of(ptr: *mut c_void) -> Option<f64> {
    unsafe {
        if let Some(arity) = crate::method_value::builtin_method_arity(ptr) {
            return Some(arity as f64);
        }
        // Reified class-accessor face (RFC 20260718-accessor-reify
        // 刀 2) — spec lengths ride the extended cell slot.
        if let Some((_, len)) = crate::method_value_class::class_accessor_meta(ptr) {
            return Some(len as f64);
        }
        if crate::method_bind::bound_cell_meta(ptr).is_some() {
            // Resolved when the cell was minted — see the bind-time
            // note on `method_bind`'s layout.
            return Some(crate::method_bind::bound_cell_length(ptr));
        }
        // B6c — a class-method face resolves its adapter's registry
        // row (the ES method arity).
        let fn_addr = crate::method_value_class::registry_addr(ptr);
        let mut name_len: u32 = 0;
        let mut arity: u32 = 0;
        let name_ptr = __torajs_fn_name_lookup(fn_addr, &mut name_len, &mut arity);
        if !name_ptr.is_null() {
            return Some(arity as f64);
        }
        None
    }
}
