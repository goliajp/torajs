//! The kernels the injected `TextEncoder` / `TextDecoder` classes call:
//! they read the string and buffer cells, run [`crate::codec`],
//! and mint the result. A program that never names either class
//! references none of them, so none of this is linked into it.

use core::ffi::{c_char, c_void};

use torajs_anyvalue::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr};
use torajs_buffer::arraybuffer::{byte_len, data_ptr, is_arraybuffer};
use torajs_buffer::dataview::is_dataview;
use torajs_buffer::typedarray::{Kind, is_typedarray, kind_of, resolve};
use torajs_rc::str_wtf8::StrWtf8;

use crate::codec::{self, DecodeFlags, DecodeState};

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_str_alloc(bytes: *const u8, len: i64) -> *mut u8;
}

/// The bytes a view or buffer holds right now, none when detached or out of bounds.
///
/// # Safety
/// `v` is a live AnyValue; the slice lives until user code runs.
#[inline(always)]
pub unsafe fn buffer_source<'a>(v: AnyValue) -> Option<&'a [u8]> {
    let span = unsafe {
        if v == VALUE_UNDEFINED {
            None
        } else if is_typedarray(v) {
            let p = as_void_ptr(v);
            resolve(p).map(|(base, len)| (base, len * kind_of(p).element_size()))
        } else if is_dataview(v) {
            torajs_buffer::dataview::resolve(as_void_ptr(v))
        } else if is_arraybuffer(v) {
            let p = as_void_ptr(v);
            let data = data_ptr(p);
            (!data.is_null()).then(|| (data, byte_len(p)))
        } else {
            return None;
        }
    };
    Some(match span {
        Some((base, len)) if len > 0 => unsafe { core::slice::from_raw_parts(base, len as usize) },
        _ => &[],
    })
}

/// Encoding §4.2 "get an encoding" answers UTF-8 for `label`.
///
/// # Safety
/// `label` is a live Str cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_label_is_utf8(label: *const c_void) -> bool {
    codec::is_utf8_label(unsafe { StrWtf8::of(label) }.as_bytes())
}

/// `TextEncoder.prototype.encode(input)`: a fresh Uint8Array, or
/// `undefined` with a pending RangeError when it cannot be that long.
///
/// # Safety
/// `s` is a live Str cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_encode(s: *const c_void) -> AnyValue {
    let bytes = codec::encode(unsafe { StrWtf8::of(s) }.as_bytes());
    unsafe { torajs_buffer::uint8array_convert::mint_uint8(&bytes) }
}

/// `TextEncoder.prototype.encodeInto(source, destination)` writes and
/// answers `read`; [`__torajs_text_encoded_len`] answers `written`
/// from it. A destination that is no Uint8Array is a TypeError.
///
/// # Safety
/// `s` is a live Str cell (borrowed); `dest` is a live AnyValue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_encode_into(s: *const c_void, dest: AnyValue) -> i64 {
    unsafe {
        if !is_typedarray(dest) || kind_of(as_void_ptr(dest)) != Kind::Uint8 {
            __torajs_throw_type_error(c"Expected Uint8Array".as_ptr());
            return 0;
        }
        let out: &mut [u8] = match resolve(as_void_ptr(dest)) {
            Some((base, len)) if len > 0 => core::slice::from_raw_parts_mut(base, len as usize),
            _ => &mut [],
        };
        codec::encode_into(StrWtf8::of(s).as_bytes(), out).0 as i64
    }
}

/// The bytes the first `units` code units of `s` take in UTF-8:
/// `encodeInto`'s `written` for its `read`.
///
/// # Safety
/// `s` is a live Str cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_encoded_len(s: *const c_void, units: f64) -> f64 {
    codec::utf8_len_of_units(unsafe { StrWtf8::of(s) }.as_bytes(), units as usize) as f64
}

/// Where a decoder's state sits in its six-byte state array.
pub const PENDING_LEN: usize = 0;
const PENDING: usize = 1;
pub const BOM_SEEN: usize = 4;
pub const DO_NOT_FLUSH: usize = 5;

/// The bits of `decode`'s flags argument.
pub const FATAL: u32 = 1;
pub const IGNORE_BOM: u32 = 2;
pub const STREAM: u32 = 4;

/// `TextDecoder.prototype.decode(input, options)`: an owned Str, or
/// null with a pending TypeError when `input` is no BufferSource or a
/// fatal decoder meets an ill-formed sequence. `state` is the decoder's
/// own six-byte Uint8Array, read and written back.
///
/// # Safety
/// `input` and `state` are live AnyValues; `state` is a Uint8Array of
/// six bytes over a buffer nothing detaches.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_decode(
    input: AnyValue,
    state: AnyValue,
    flags: f64,
) -> *mut u8 {
    unsafe {
        let Some(bytes) = buffer_source(input) else {
            __torajs_throw_type_error(
                c"TextDecoder.decode expects an ArrayBuffer or TypedArray".as_ptr(),
            );
            return core::ptr::null_mut();
        };
        // SAFETY: the decoder's private array is never detached
        let (base, _) = resolve(as_void_ptr(state)).unwrap_unchecked();
        let cells = core::slice::from_raw_parts_mut(base, 6);
        let mut st = DecodeState {
            pending: [cells[PENDING], cells[PENDING + 1], cells[PENDING + 2]],
            pending_len: cells[PENDING_LEN],
            bom_seen: cells[BOM_SEEN] != 0,
            do_not_flush: cells[DO_NOT_FLUSH] != 0,
        };
        let bits = flags as u32;
        let flags = DecodeFlags {
            fatal: bits & FATAL != 0,
            ignore_bom: bits & IGNORE_BOM != 0,
            stream: bits & STREAM != 0,
        };
        let out = codec::decode(&mut st, bytes, flags);
        cells[PENDING..PENDING + 3].copy_from_slice(&st.pending);
        cells[PENDING_LEN] = st.pending_len;
        cells[BOM_SEEN] = u8::from(st.bom_seen);
        cells[DO_NOT_FLUSH] = u8::from(st.do_not_flush);
        match out {
            Ok(text) => __torajs_str_alloc(text.as_ptr(), text.len() as i64),
            Err(codec::DecodeError) => {
                __torajs_throw_type_error(
                    c"The encoded data was not valid for encoding utf-8".as_ptr(),
                );
                core::ptr::null_mut()
            }
        }
    }
}
