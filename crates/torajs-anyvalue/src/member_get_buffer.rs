//! §25.1.6 `ArrayBuffer.prototype` accessors, read through the
//! any-lane member probe (RFC 20260823-typedarray-substrate 刀 1).
//!
//! These are prototype accessors, not own properties, so this answers
//! a **[[Get]]** — which walks the chain — and deliberately says
//! nothing about own-key enumeration. `Object.keys(buf)` stays empty
//! because the own-keys kernel is a different question and is not
//! touched here.
//!
//! The substrate lives in `torajs-buffer`, which depends on this
//! crate for the NaN-box encoding; the edge back is therefore
//! `extern "C"` only. Each getter re-checks the receiver tag, which
//! is a load and a compare — cheap enough that duplicating the
//! predicate on this side would buy nothing but a second place for
//! it to drift.

use core::ffi::c_void;

use torajs_rc::{AnySlotTag, Tag};

use crate::nanbox::AnyValue;

mod numeric_key;
pub(crate) mod proto_key;

pub(crate) use numeric_key::canonical_numeric_key;

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    fn __torajs_arraybuffer_byte_length(av: AnyValue) -> i64;
    fn __torajs_arraybuffer_max_byte_length(av: AnyValue) -> i64;
    fn __torajs_arraybuffer_resizable(av: AnyValue) -> i64;
    fn __torajs_arraybuffer_detached(av: AnyValue) -> i64;
    fn __torajs_arraybuffer_immutable(av: AnyValue) -> i64;
    fn __torajs_typedarray_length(av: AnyValue) -> i64;
    fn __torajs_typedarray_byte_length(av: AnyValue) -> i64;
    fn __torajs_typedarray_byte_offset(av: AnyValue) -> i64;
    fn __torajs_typedarray_buffer(av: AnyValue) -> AnyValue;
    fn __torajs_typedarray_bytes_per_element(av: AnyValue) -> i64;
    fn __torajs_dataview_byte_length(av: AnyValue) -> i64;
    fn __torajs_dataview_byte_offset(av: AnyValue) -> i64;
    fn __torajs_dataview_buffer(av: AnyValue) -> AnyValue;
}

/// The view's current element count (re-derived each call — a
/// tracking view over a resizable buffer changes length without
/// being touched). Detached answers 0.
///
/// # Safety
/// `recv` is a live TypedArray AnyValue.
pub(crate) unsafe fn typedarray_len(recv: AnyValue) -> i64 {
    unsafe { __torajs_typedarray_length(recv) }
}

/// Does `tag` name a cell whose accessors this module answers? One
/// question asked once, so the two probe channels each keep a single
/// match arm instead of one per buffer-family tag.
#[inline]
pub(crate) fn is_buffer_family(tag: u16) -> bool {
    tag == Tag::ArrayBuffer as u16 || tag == Tag::TypedArray as u16 || tag == Tag::DataView as u16
}

/// The accessor pair for whichever buffer-family cell `recv` is.
///
/// # Safety
/// `recv` is a live ArrayBuffer or TypedArray AnyValue; `key` is
/// NULL or a live Str cell.
pub(crate) unsafe fn buffer_family_prop(
    recv: AnyValue,
    key: *const c_void,
    tag: u16,
) -> Option<(u64, u64)> {
    if tag == Tag::TypedArray as u16 {
        return unsafe { typedarray_prop(recv, key) };
    }
    if tag == Tag::DataView as u16 {
        return unsafe { dataview_prop(recv, key) };
    }
    unsafe { arraybuffer_prop(recv, key) }
}

/// The `(tag, value)` probe pair for an ArrayBuffer receiver, or
/// `None` when the key names none of the five accessors and the read
/// belongs to the builtin-method reify.
///
/// # Safety
/// `recv` is a live ArrayBuffer AnyValue; `key` is NULL or a live Str
/// cell.
pub(crate) unsafe fn arraybuffer_prop(recv: AnyValue, key: *const c_void) -> Option<(u64, u64)> {
    unsafe {
        if crate::prop_has::key_is(key, b"byteLength") {
            return Some(num(__torajs_arraybuffer_byte_length(recv)));
        }
        if crate::prop_has::key_is(key, b"maxByteLength") {
            return Some(num(__torajs_arraybuffer_max_byte_length(recv)));
        }
        if crate::prop_has::key_is(key, b"resizable") {
            return Some(boolean(__torajs_arraybuffer_resizable(recv)));
        }
        if crate::prop_has::key_is(key, b"detached") {
            return Some(boolean(__torajs_arraybuffer_detached(recv)));
        }
        if crate::prop_has::key_is(key, b"immutable") {
            return Some(boolean(__torajs_arraybuffer_immutable(recv)));
        }
        None
    }
}

/// The §23.2.3 accessors a typed array answers on the probe pair.
/// `buffer` is the one that hands back a cell, and the probe pair is
/// a BORROW convention — so the reference the getter takes is given
/// straight back and the pair carries the cell unowned, exactly like
/// every other heap answer on this channel.
///
/// # Safety
/// `recv` is a live TypedArray AnyValue; `key` is NULL or a live Str
/// cell.
pub(crate) unsafe fn typedarray_prop(recv: AnyValue, key: *const c_void) -> Option<(u64, u64)> {
    unsafe {
        if crate::prop_has::key_is(key, b"length") {
            return Some(num(__torajs_typedarray_length(recv)));
        }
        if crate::prop_has::key_is(key, b"byteLength") {
            return Some(num(__torajs_typedarray_byte_length(recv)));
        }
        if crate::prop_has::key_is(key, b"byteOffset") {
            return Some(num(__torajs_typedarray_byte_offset(recv)));
        }
        if crate::prop_has::key_is(key, b"BYTES_PER_ELEMENT") {
            return Some(num(__torajs_typedarray_bytes_per_element(recv)));
        }
        if crate::prop_has::key_is(key, b"buffer") {
            let owned = __torajs_typedarray_buffer(recv);
            crate::__torajs_anyv_rc_dec(owned);
            return Some((
                AnySlotTag::Heap as u64,
                crate::nanbox::as_void_ptr(owned) as u64,
            ));
        }
        None
    }
}

/// %TypedArray.prototype%'s four accessors as (getter id, name) — the
/// one table both the key probe and the own-name enumeration read.
pub(crate) const TYPEDARRAY_ACCESSORS: &[(i64, &str)] = &[
    (
        torajs_rc::any_method_buffer::ANY_METHOD_GET_TA_BUFFER,
        "buffer",
    ),
    (
        torajs_rc::any_method_buffer::ANY_METHOD_GET_TA_BYTE_LENGTH,
        "byteLength",
    ),
    (
        torajs_rc::any_method_buffer::ANY_METHOD_GET_TA_BYTE_OFFSET,
        "byteOffset",
    ),
    (
        torajs_rc::any_method_buffer::ANY_METHOD_GET_TA_LENGTH,
        "length",
    ),
];

/// The getter id `key` names on %TypedArray.prototype%, if any.
///
/// # Safety
/// `key` is a live Str cell.
pub(crate) unsafe fn typedarray_accessor_mid(key: *const c_void) -> Option<i64> {
    TYPEDARRAY_ACCESSORS
        .iter()
        .find(|(_, name)| unsafe { crate::prop_has::key_is(key, name.as_bytes()) })
        .map(|(mid, _)| *mid)
}

/// A reified %TypedArray.prototype% getter invoked on `recv` — `None`
/// when `mid` is not one of the four. §23.2.3.1 step 2-3 / .2 / .3 /
/// .21: a receiver without [[TypedArrayName]] is a TypeError (a
/// DataView has [[ViewedArrayBuffer]] but not that slot, which is what
/// `this-has-no-typedarrayname-internal` pins). The answer is owned.
///
/// # Safety
/// `recv` is a valid AnyValue.
pub(crate) unsafe fn typedarray_accessor_call(recv: AnyValue, mid: i64) -> Option<AnyValue> {
    use torajs_rc::any_method_buffer as buf;
    if let Some(out) = unsafe { crate::buffer_proto_accessors::buffer_accessor_call(recv, mid) } {
        return Some(out);
    }
    if !(buf::ANY_METHOD_GET_TA_BUFFER..=buf::ANY_METHOD_GET_TA_LENGTH).contains(&mid) {
        return None;
    }
    if let Some(msg) = crate::method_call_buffer::family_rejects_receiver(
        crate::method_value::family::TYPEDARRAY_PROTO_FAMILY,
        recv,
    ) {
        unsafe { __torajs_throw_type_error(msg.as_ptr()) };
        return Some(crate::nanbox::VALUE_UNDEFINED);
    }
    let n = |v: i64| crate::nanbox_encode::__torajs_anyv_box_i64(v);
    Some(unsafe {
        match mid {
            buf::ANY_METHOD_GET_TA_BUFFER => __torajs_typedarray_buffer(recv),
            buf::ANY_METHOD_GET_TA_BYTE_LENGTH => n(__torajs_typedarray_byte_length(recv)),
            buf::ANY_METHOD_GET_TA_BYTE_OFFSET => n(__torajs_typedarray_byte_offset(recv)),
            _ => n(__torajs_typedarray_length(recv)),
        }
    })
}

/// The §25.3.4 accessors a DataView answers on the probe pair.
/// `byteLength` / `byteOffset` throw a TypeError over a detached
/// buffer or an out-of-bounds view (the kernels own that — unlike
/// the typed-array getters, which answer 0 there); `buffer` answers
/// regardless, same borrow shape as the typed-array arm's.
///
/// # Safety
/// `recv` is a live DataView AnyValue; `key` is NULL or a live Str
/// cell.
pub(crate) unsafe fn dataview_prop(recv: AnyValue, key: *const c_void) -> Option<(u64, u64)> {
    unsafe {
        if crate::prop_has::key_is(key, b"byteLength") {
            return Some(num(__torajs_dataview_byte_length(recv)));
        }
        if crate::prop_has::key_is(key, b"byteOffset") {
            return Some(num(__torajs_dataview_byte_offset(recv)));
        }
        if crate::prop_has::key_is(key, b"buffer") {
            let owned = __torajs_dataview_buffer(recv);
            crate::__torajs_anyv_rc_dec(owned);
            return Some((
                AnySlotTag::Heap as u64,
                crate::nanbox::as_void_ptr(owned) as u64,
            ));
        }
        None
    }
}

/// A byte count on the probe pair. JS numbers are doubles and the
/// F64 channel is the one that never has to decide whether a count
/// is small enough for the integer lane.
#[inline]
fn num(n: i64) -> (u64, u64) {
    (AnySlotTag::F64 as u64, (n as f64).to_bits())
}

#[inline]
fn boolean(b: i64) -> (u64, u64) {
    (AnySlotTag::Bool as u64, u64::from(b != 0))
}
