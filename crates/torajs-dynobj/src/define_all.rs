//! `Object.defineProperties(obj, props)` / `Object.create(proto,
//! props)` — runtime props walk (RFC 20260712-object-create-define-props
//! chunk 2).
//!
//! Spec §20.1.2.3.1 ObjectDefineProperties: walk the props object's
//! enumerable own keys in OwnPropertyKeys order, ToPropertyDescriptor
//! each value (must be an object, else TypeError), then apply every
//! descriptor. The two phases are kept separate exactly as the spec
//! writes them — all descriptors are read **before** the first define
//! fires, which also makes `defineProperties(o, o)` safe (defines
//! resize `obj`'s dense array; a single-phase walk over `props ==
//! obj` would iterate a freed buffer).
//!
//! Each per-key define routes through
//! [`crate::define::__torajs_dynobj_define_from_desc`] (data +
//! accessor descriptors, pending-TypeError on validation failure);
//! the walk stops at the first pending throw.

use core::ffi::c_void;

use crate::nanbox;

use crate::accessor::TAG_ACCESSOR_PAIR;
use crate::define_from_desc::__torajs_dynobj_define_from_desc;
use crate::get::type_tag;
use crate::layout::{
    BUCKET_FLAG_ENUMERABLE, CELL_PROPS_OFF, DYNOBJ_KEY_HOLE, TAG_ARR_HDR, TAG_CLOSURE_HDR,
    TAG_DYNOBJ, TAG_OBJ, TAG_SYMBOL_KEY,
};

/// Primitive-wrapper tags (RFC 20260716 刀 2b / 刀 5). All three share
/// the `[header:8][value:8][props:8]` layout; the expando dynobj slot
/// lives at `+16` (mirror of `torajs-wrapper::WRAPPER_PROPS_OFF`).
const TAG_NUMBER_WRAPPER: u16 = torajs_abi::Tag::NumberWrapper as u16;
const TAG_STRING_WRAPPER: u16 = torajs_abi::Tag::StringWrapper as u16;
const TAG_BOOLEAN_WRAPPER: u16 = torajs_abi::Tag::BooleanWrapper as u16;
const WRAPPER_PROPS_OFF: usize = torajs_abi::wrapper::PROPS_OFF;
use crate::probe::{bucket_flags, bucket_key_ptr, entries, entries_len};

unsafe extern "C" {
    #[link_name = "__torajs_calloc"]
    fn calloc(size: usize) -> *mut c_void;
    #[link_name = "__torajs_free"]
    fn free(p: *mut c_void, size: usize);
    fn __torajs_throw_type_error(msg: *const u8);
    fn __torajs_throw_check() -> i64;
    fn __torajs_accessor_invoke_getter(pair: *const c_void, recv_anyv: u64) -> u64;
    fn __torajs_value_drop_heap(p: *mut c_void);
    /// torajs-meta struct_enum — own enumerable layout keys of a
    /// `TAG_OBJ` struct cell as a fresh `Arr<Str>` (minted keys);
    /// `include_nonenum` 0 = the §20.1.2.3.1 enumerable walk. The
    /// declaration used to omit that parameter (rotation 652): the
    /// kernel read a garbage second register and, on an Error
    /// instance, listed `message` / `stack` — string values the
    /// descriptor gate then refused.
    fn __torajs_anyv_struct_keys(v: u64, include_nonenum: i64) -> *mut c_void;
    /// torajs-meta — §20.1.2.17 own enumerable string keys of ANY
    /// receiver as a fresh `Arr<Str>` (rotation 652: the container
    /// arm for every cell kind that is not a dynobj / closure / array
    /// / wrapper / struct — a Date, a RegExp, an Error, a Promise …
    /// carrying descriptors as expandos).
    fn __torajs_anyv_own_keys(v: u64, include_nonenum: i64) -> *mut c_void;
    /// torajs-anyvalue member probes — the struct arm answers layout
    /// fields borrow-shaped, accessors via the tag-6 sentinel.
    fn __torajs_any_member_get_tag(recv: u64, key: *const c_void) -> u64;
    fn __torajs_any_member_get_value(recv: u64, key: *const c_void) -> u64;
    fn __torajs_any_accessor_get(recv: u64, key: *const c_void, pair_bits: u64) -> u64;
}

/// `struct_probe::ANY_ACCESSOR_TAG` mirror — member-get tag channel's
/// accessor sentinel.
const ANY_ACCESSOR_TAG: u64 = torajs_abi::ANY_ACCESSOR_TAG;

/// torajs-arr cell layout mirrors (`layout.rs` B1 fixed cell).
const ARR_LEN_OFF: usize = torajs_abi::arr::ARR_LEN_OFF;
const ARR_DATA_PTR_OFF: usize = torajs_abi::arr::ARR_DATA_PTR_OFF;

/// NaN-box slot tag mirror (`torajs_anyvalue::AnySlotTag::Heap`).
const ANY_HEAP: u64 = torajs_abi::AnySlotTag::Heap as u64;

/// Per-entry stride in the Phase-1 buffer: `[key_ptr, desc_ptr, owned_flag]`.
/// The owned flag distinguishes borrowed props-entry descs (owned=0, the
/// pre-刀-23 shape) from accessor-getter products (owned=1, need a
/// `__torajs_value_drop_heap` when the buffer is released).
const BUF_STRIDE_U64: usize = 3;
const BUF_STRIDE_BYTES: usize = BUF_STRIDE_U64 * 8;

/// Release the Phase-1 buffer, dropping any owned getter products still
/// parked in it. Every error / normal exit routes through here so the
/// owned-vs-borrowed accounting cannot drift.
unsafe fn release_buf(buf: *mut u64, buf_bytes: usize, n: usize) {
    for j in 0..n {
        if unsafe { *buf.add(j * BUF_STRIDE_U64 + 2) } != 0 {
            let desc = unsafe { *buf.add(j * BUF_STRIDE_U64 + 1) } as *mut c_void;
            if !desc.is_null() {
                unsafe { __torajs_value_drop_heap(desc) };
            }
        }
    }
    unsafe { free(buf as *mut c_void, buf_bytes) };
}

/// `__torajs_dynobj_define_properties_from(obj_slot, props)` — apply
/// every enumerable own entry of the `props` dynobj as a property
/// descriptor on `*obj_slot`. Keys are borrowed from `props` entries
/// (`define_apply` incs on a fresh define); descriptor values must be
/// dynobj cells (else the §20.1.2.3.1 step-5b TypeError).
///
/// # Safety
/// `obj_slot` points at a live `*mut c_void` (dynobj or NULL).
/// `props` is a dynobj heap pointer or NULL. Caller must check for
/// pending throw after return.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_define_properties_from(
    obj_slot: *mut *mut c_void,
    props: *const c_void,
) {
    if props.is_null() {
        return;
    }
    // Dynobj-backed receivers carry define storage directly; a
    // Closure receiver (T-27 Function-as-Object, RFC 20260721 刀 2)
    // defines onto its lazy expando dynobj at +24 — recurse with the
    // expando slot (same shape as `define_apply`'s closure arm; the
    // closure cell itself never relocates). Any other foreign cell
    // in the slot must not be probed as a dynobj dense array (Arr /
    // Date / RegExp / Error receivers are the RFC backlog).
    let obj = unsafe { *obj_slot };
    if obj.is_null() {
        return;
    }
    if unsafe { type_tag(obj) } == TAG_CLOSURE_HDR {
        let props_slot = unsafe { obj.cast::<u8>().add(CELL_PROPS_OFF) } as *mut *mut c_void;
        unsafe {
            if (*props_slot).is_null() {
                *props_slot = crate::alloc::__torajs_dynobj_alloc();
            }
            __torajs_dynobj_define_properties_from(props_slot, props);
        }
        return;
    }
    if unsafe { type_tag(obj) } != TAG_DYNOBJ {
        return;
    }
    // Spec §20.1.2.3.1 ObjectDefineProperties walks `props`'s
    // OwnPropertyKeys — every JS object shape qualifies, not just
    // DynObj. Function / Array / Number / String / Boolean wrapper
    // cells own an expando dynobj slot; walk that when present. A
    // NULL expando (no `props.foo = ...` ever written) iterates zero
    // enumerable own keys — spec-valid: `Object.create({}, function(){})`
    // returns `obj` untouched. TAG_OBJ (static-layout struct) walks
    // its layout via `define_all_from_struct`.
    let source_tag = unsafe { type_tag(props) };
    // The §20.1.2.3.1 step 3.b [[Get]] receiver stays the ORIGINAL
    // `props` object (the shadow below narrows to its entry storage —
    // a wrapper's expando table is not the `this` a getter sees).
    let props_recv = nanbox::box_from_pair(ANY_HEAP as i64, props as i64);
    let props: *const c_void = match source_tag {
        TAG_DYNOBJ => props,
        TAG_CLOSURE_HDR | TAG_ARR_HDR => {
            let expando =
                unsafe { *(props.cast::<u8>().add(CELL_PROPS_OFF) as *const *const c_void) };
            if expando.is_null() {
                return;
            }
            expando
        }
        TAG_NUMBER_WRAPPER | TAG_STRING_WRAPPER | TAG_BOOLEAN_WRAPPER => {
            let expando =
                unsafe { *(props.cast::<u8>().add(WRAPPER_PROPS_OFF) as *const *const c_void) };
            if expando.is_null() {
                return;
            }
            expando
        }
        TAG_OBJ => {
            // Static-layout struct container — its own enumerable
            // walk is the layout, not a dynobj entry table.
            return unsafe { define_all_from_keys(obj_slot, props, false) };
        }
        _ => {
            // Every other object kind (rotation 652 — `Object.create({},
            // new Date(0))` with the descriptor defined on the Date):
            // the generic own-keys walk reads whatever bag the shape
            // keeps, through the same [[Get]] the struct arm uses.
            return unsafe { define_all_from_keys(obj_slot, props, true) };
        }
    };
    let len = unsafe { entries_len(props) } as usize;
    if len == 0 {
        return;
    }
    // Phase 1 — collect (key, desc, owned) triples for every enumerable
    // own entry, validating each descriptor is an object.
    let buf_bytes = len * BUF_STRIDE_BYTES;
    let buf = unsafe { calloc(buf_bytes) } as *mut u64;
    let mut n = 0usize;
    for i in 0..len {
        let e = unsafe { entries(props).add(i) };
        let kp_tagged = unsafe { (*e).key_ptr_tagged };
        if kp_tagged == DYNOBJ_KEY_HOLE {
            continue;
        }
        if bucket_flags(kp_tagged) & BUCKET_FLAG_ENUMERABLE == 0 {
            continue;
        }
        let (d_tag, d_val, owned) = match unsafe { resolve_desc_value((*e).value_anyv, props_recv) }
        {
            Some(triple) => triple,
            None => {
                // Getter threw — release the already-collected buffer
                // (owned entries drop) and propagate the pending throw.
                unsafe { release_buf(buf, buf_bytes, n) };
                return;
            }
        };
        // 刀 3 (RFC 20260714-t262-top-clusters) — §8.10.5
        // ToPropertyDescriptor accepts ANY object: a Closure / Arr
        // descriptor (test262's `descObj = function(){};
        // descObj.configurable = true`) reads its expando fields —
        // `define_from_desc` already dispatches per desc-cell shape,
        // so the gate here matches its accept set instead of
        // dynobj-only. Rotation 131 — primitive WRAPPER cells
        // (`new String()` as a descriptor, Object/create 15.2.3.5-4
        // family) are true objects per §6.2.6.5 and join the set;
        // their fields read off the +16 expando. Primitive Str /
        // Symbol / BigInt / AccessorPair stay out.
        //
        // RFC 20260716 刀 22 — extend accept to include `TAG_OBJ`
        // (static-layout ObjectLit cells) so a desc value like
        // `{value: {}, enumerable: true}` propagated through
        // `Object.defineProperty(props, ...)` clears this gate; the
        // dispatcher's `_ => null` fallback treats such a cell as an
        // empty descriptor (create with all-false flags,
        // `value = undefined`). Str / Symbol / AccessorPair /
        // BigInt / Wrapper cells stay OUT of the accept set — a
        // primitive string `"abc"` descriptor and a "no-getter" own
        // accessor entry (spec-Get(props, key) = undefined) must
        // both hit the §6.2.6.5 step-1 TypeError, not the empty-desc
        // fallback (regression witnessed by
        // `test262:S15.2.3.5-4-{26,45}` when the accept was widened
        // to all heap cells).
        let desc_ok = d_tag == ANY_HEAP
            && d_val != 0
            && desc_kind_is_object(unsafe { type_tag(d_val as *const c_void) });
        if !desc_ok {
            // Reject path — if the accessor getter returned a heap
            // value that failed the accept gate (e.g. primitive Str),
            // its +1 rc must be released here since it never lands in
            // the buffer that `release_buf` walks.
            if owned && d_tag == ANY_HEAP && d_val != 0 {
                unsafe { __torajs_value_drop_heap(d_val as *mut c_void) };
            }
            unsafe {
                __torajs_throw_type_error(
                    c"Property description must be an object.".as_ptr() as *const u8
                );
                release_buf(buf, buf_bytes, n);
            }
            return;
        }
        unsafe {
            *buf.add(n * BUF_STRIDE_U64) = bucket_key_ptr(kp_tagged) as u64;
            *buf.add(n * BUF_STRIDE_U64 + 1) = d_val;
            *buf.add(n * BUF_STRIDE_U64 + 2) = owned as u64;
        }
        n += 1;
    }
    // Phase 2 — apply in collection order; stop at the first pending
    // throw (non-configurable redefine / bad accessor field).
    // `define_from_desc` borrows `desc` (no rc consumed), so owned
    // getter products still need `release_buf` to drop their +1 rc
    // whether Phase 2 ran them or broke out early.
    for j in 0..n {
        let key = unsafe { *buf.add(j * BUF_STRIDE_U64) } as *mut c_void;
        let desc = unsafe { *buf.add(j * BUF_STRIDE_U64 + 1) } as *const c_void;
        unsafe { __torajs_dynobj_define_from_desc(obj_slot, key, desc) };
        if unsafe { __torajs_throw_check() } != 0 {
            break;
        }
    }
    unsafe { release_buf(buf, buf_bytes, n) };
}

/// RFC 20260716 刀 23 — spec §20.1.2.3.1 step 3.b [[Get]](props, key).
/// An accessor own entry (raw value is `AccessorPair`) invokes its getter
/// (spec §10.1.8.1) and routes the OWNED result to the caller. A pair
/// with no getter yields `undefined`; a throwing getter surfaces as a
/// pending throw. Returns `None` iff the getter threw — caller must
/// release its buffer and propagate the pending throw; the invoke-getter
/// never plants a live ref on the throw exit, so nothing new to drop.
///
/// # Safety
/// `desc_anyv` is a valid AnyValue (unbox arms fed by tagged unions);
/// `props_recv` is a live boxed heap receiver; caller must check for
/// pending throw before consuming the returned triple.
unsafe fn resolve_desc_value(desc_anyv: u64, props_recv: u64) -> Option<(u64, u64, bool)> {
    let raw_tag = nanbox::unbox_tag(desc_anyv) as u64;
    let raw_val = unsafe { nanbox::unbox_value(desc_anyv) } as u64;
    if raw_tag == ANY_HEAP
        && raw_val != 0
        && unsafe { type_tag(raw_val as *const c_void) } == TAG_ACCESSOR_PAIR
    {
        let g = unsafe { __torajs_accessor_invoke_getter(raw_val as *const c_void, props_recv) };
        if unsafe { __torajs_throw_check() } != 0 {
            return None;
        }
        Some((
            nanbox::unbox_tag(g) as u64,
            unsafe { nanbox::unbox_value(g) } as u64,
            true,
        ))
    } else {
        Some((raw_tag, raw_val, false))
    }
}

/// Release the minted layout-keys array (owned Str elements; the arr
/// elem kind is UNSET so its drop can't cascade — obj_assign twin).
unsafe fn release_struct_keys(keys: *mut c_void, len: usize, data: *const u64) {
    for i in 0..len {
        let key = unsafe { data.add(i).read() } as *mut c_void;
        if !key.is_null() {
            unsafe { __torajs_value_drop_heap(key) };
        }
    }
    unsafe { __torajs_value_drop_heap(keys) };
}

/// §6.2.6.5 step 1 — `Type(Obj) is Object`. Every heap cell kind is
/// an object except the primitive cells (Str / Symbol / BigInt) and
/// an AccessorPair, which is not a value at all: a no-getter own
/// accessor reads as spec-Get undefined and must hit the step-1
/// TypeError (test262 S15.2.3.5-4-{26,45} — the regression the first
/// "accept every heap cell" attempt shipped). Rotation 652 turned the
/// whitelist into this: a Date / RegExp / Error / Promise / Map
/// descriptor carrying its fields as expandos is an object too.
fn desc_kind_is_object(t: u16) -> bool {
    /// `torajs_rc::Tag::Str` / `Tag::BigInt` mirrors (this crate keeps
    /// its own tag constants; see `layout.rs`).
    const TAG_STR_HDR: u16 = torajs_abi::Tag::Str as u16;
    const TAG_BIGINT_HDR: u16 = torajs_abi::Tag::BigInt as u16;
    !(t == TAG_STR_HDR || t == TAG_SYMBOL_KEY || t == TAG_BIGINT_HDR || t == TAG_ACCESSOR_PAIR)
}

/// A keyed `props` container — the `TAG_OBJ` struct (layout fields) or,
/// with `generic`, any other object kind through the own-keys walk
/// (rotation 652) — §20.1.2.3.1 over its keys. Same two-phase shape
/// as the dynobj walk (every
/// descriptor validates before the first apply; a getter field runs
/// once via [[Get]]): Phase 1 probes each layout key through the
/// anyvalue member channel (borrow-shaped; accessor sentinel routes
/// through `any_accessor_get`, owned) into the shared triple buffer,
/// Phase 2 applies via `define_from_desc` in field order.
unsafe fn define_all_from_keys(obj_slot: *mut *mut c_void, props: *const c_void, generic: bool) {
    let props_anyv = nanbox::box_from_pair(ANY_HEAP as i64, props as i64);
    let keys = if generic {
        unsafe { __torajs_anyv_own_keys(props_anyv, 0) }
    } else {
        unsafe { __torajs_anyv_struct_keys(props_anyv, 0) }
    };
    // null: the walk raised (a module namespace field in its dead zone)
    if keys.is_null() {
        return;
    }
    let klen = unsafe { (keys.cast::<u8>().add(ARR_LEN_OFF) as *const u64).read() } as usize;
    let kdata = unsafe { (keys.cast::<u8>().add(ARR_DATA_PTR_OFF) as *const *const u64).read() };
    if klen == 0 {
        return unsafe { release_struct_keys(keys, klen, kdata) };
    }
    let buf_bytes = klen * BUF_STRIDE_BYTES;
    let buf = unsafe { calloc(buf_bytes) } as *mut u64;
    let mut n = 0usize;
    for i in 0..klen {
        let key = unsafe { kdata.add(i).read() } as *mut c_void;
        if key.is_null() {
            continue;
        }
        let tag = unsafe { __torajs_any_member_get_tag(props_anyv, key) };
        let (d_tag, d_val, owned) = if tag == ANY_ACCESSOR_TAG {
            let pair_bits = unsafe { __torajs_any_member_get_value(props_anyv, key) };
            let g = unsafe { __torajs_any_accessor_get(props_anyv, key, pair_bits) };
            if unsafe { __torajs_throw_check() } != 0 {
                unsafe { release_buf(buf, buf_bytes, n) };
                return unsafe { release_struct_keys(keys, klen, kdata) };
            }
            let gt = nanbox::unbox_tag(g) as u64;
            let gv = unsafe { nanbox::unbox_value(g) } as u64;
            (gt, gv, true)
        } else {
            let v = unsafe { __torajs_any_member_get_value(props_anyv, key) };
            (tag, v, false)
        };
        // Accept gate — mirror of the dynobj walk's desc_ok above.
        let desc_ok = d_tag == ANY_HEAP
            && d_val != 0
            && desc_kind_is_object(unsafe { type_tag(d_val as *const c_void) });
        if !desc_ok {
            if owned && d_tag == ANY_HEAP && d_val != 0 {
                unsafe { __torajs_value_drop_heap(d_val as *mut c_void) };
            }
            unsafe {
                __torajs_throw_type_error(
                    c"Property description must be an object.".as_ptr() as *const u8
                );
                release_buf(buf, buf_bytes, n);
            }
            return unsafe { release_struct_keys(keys, klen, kdata) };
        }
        unsafe {
            *buf.add(n * BUF_STRIDE_U64) = key as u64;
            *buf.add(n * BUF_STRIDE_U64 + 1) = d_val;
            *buf.add(n * BUF_STRIDE_U64 + 2) = owned as u64;
        }
        n += 1;
    }
    for j in 0..n {
        let key = unsafe { *buf.add(j * BUF_STRIDE_U64) } as *mut c_void;
        let desc = unsafe { *buf.add(j * BUF_STRIDE_U64 + 1) } as *const c_void;
        unsafe { __torajs_dynobj_define_from_desc(obj_slot, key, desc) };
        if unsafe { __torajs_throw_check() } != 0 {
            break;
        }
    }
    unsafe { release_buf(buf, buf_bytes, n) };
    unsafe { release_struct_keys(keys, klen, kdata) };
}
