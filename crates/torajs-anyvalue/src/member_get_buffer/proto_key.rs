//! §7.3.12 HasProperty's prototype half for the buffer families: the
//! names a family's prototype owns, without calling any accessor.

use core::ffi::c_void;

use torajs_rc::Tag;

/// §7.3.12 HasProperty's prototype half for a buffer-family
/// receiver: does the family's PROTOTYPE own `key`? Name-level only
/// — `in` never invokes a getter, so this must not touch the
/// accessor kernels (an out-of-bounds DataView still answers true
/// for "byteLength" without throwing).
///
/// # Safety
/// `key` is NULL or a live Str cell.
pub(crate) unsafe fn buffer_proto_key(recv: *const c_void, tag: u16, key: *const c_void) -> bool {
    let names: &[&[u8]] = if tag == Tag::TypedArray as u16 {
        &[
            b"length",
            b"byteLength",
            b"byteOffset",
            b"buffer",
            b"BYTES_PER_ELEMENT",
        ]
    } else if tag == Tag::DataView as u16 {
        &[b"byteLength", b"byteOffset", b"buffer"]
    } else {
        &[
            b"byteLength",
            b"maxByteLength",
            b"resizable",
            b"detached",
            b"immutable",
        ]
    };
    for n in names {
        if unsafe { crate::prop_has::key_is(key, n) } {
            return true;
        }
    }
    // Interned prototype methods — the same per-tag support tables
    // the method dispatch resolves with.
    if key.is_null() {
        return false;
    }
    let k = unsafe { crate::prop_has::key_bytes(key) };
    let Ok(name) = core::str::from_utf8(k.as_bytes()) else {
        return false;
    };
    let mid = torajs_rc::any_method_intern::any_method_id(name);
    if mid == torajs_rc::ANY_METHOD_UNKNOWN {
        return false;
    }
    if tag == Tag::TypedArray as u16 {
        unsafe { crate::method_support::typedarray_supports_on(recv, mid) }
    } else if tag == Tag::ArrayBuffer as u16 {
        crate::method_support::arraybuffer_supports(mid)
    } else {
        crate::method_support::dataview_supports(mid)
    }
}

/// [`buffer_proto_key`] at the C edge — torajs-rc's `in` kernel
/// reaches it link-time (that crate keeps zero Cargo deps).
///
/// # Safety
/// `key` is NULL or a live Str cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_buffer_family_proto_key(
    recv: *const c_void,
    tag: i64,
    key: *const c_void,
) -> i64 {
    unsafe { buffer_proto_key(recv, tag as u16, key) as i64 }
}
