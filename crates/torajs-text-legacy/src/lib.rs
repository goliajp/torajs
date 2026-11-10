//! The decode kernels of a `TextDecoder` whose encoding is not UTF-8:
//! one per decoder (each single-byte index, x-user-defined, UTF-16LE,
//! UTF-16BE, and in [`cjk`] each multi-byte encoding), and the label
//! lookup, name and dispatch kernels a decoder whose label the compiler
//! cannot read calls.
//!
//! A program links only the kernels it names, and a kernel only the
//! index it decodes with: a decoder built from a literal label calls
//! that encoding's kernel, and only a label known at run time alone
//! reaches [`__torajs_text_decode_kind`], which links them all. The
//! archive is apart from torajs-text-codec's, so a program that decodes
//! UTF-8 alone links that archive exactly as before these kernels.

use core::ffi::{c_char, c_void};

use torajs_anyvalue::nanbox::{AnyValue, as_void_ptr};
use torajs_buffer::typedarray::resolve;
use torajs_encoding::utf16::{Endian, Utf16Decoder};
use torajs_encoding::{DecodeError, Encoding, Family, index, single_byte};
use torajs_rc::str_wtf8::StrWtf8;

use torajs_text_codec::ffi::{
    BOM_SEEN, DO_NOT_FLUSH, FATAL, IGNORE_BOM, PENDING_LEN, STREAM, buffer_source,
};

pub mod cjk;

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_str_alloc(bytes: *const u8, len: i64) -> *mut u8;
    // the UTF-8 kernel, in torajs-text-codec's archive
    fn __torajs_text_decode(input: AnyValue, state: AnyValue, flags: f64) -> *mut u8;
}

/// A decoder's state bytes, the first six of its state array.
///
/// # Safety
/// `state` is a live Uint8Array of six bytes or more over a buffer
/// nothing detaches, and nothing else borrows it.
unsafe fn state_cells<'a>(state: AnyValue) -> &'a mut [u8] {
    // SAFETY: the decoder's private array is never detached
    let (base, _) = unsafe { resolve(as_void_ptr(state)).unwrap_unchecked() };
    unsafe { core::slice::from_raw_parts_mut(base, 6) }
}

/// One decoder's step over a chunk: its state cells, the bytes, whether
/// this is the end of the queue, and `fatal`.
type Run<'a> =
    &'a mut dyn FnMut(&mut [u8], &[u8], bool, bool, &mut Vec<u8>) -> Result<(), DecodeError>;

/// §8.2.1 `decode(input, options)` around one decoder: the reset unless
/// the last call streamed, then the decoder, then the BOM (for UTF-16
/// alone, `bom`) once per stream. `name` is the encoding's name in
/// lowercase, for the TypeError.
///
/// # Safety
/// As torajs-text-codec's `__torajs_text_decode`.
unsafe fn decode_framed(
    input: AnyValue,
    state: AnyValue,
    flags: f64,
    name: &str,
    bom: bool,
    run: Run<'_>,
) -> *mut u8 {
    unsafe {
        let Some(bytes) = buffer_source(input) else {
            __torajs_throw_type_error(
                c"TextDecoder.decode expects an ArrayBuffer or TypedArray".as_ptr(),
            );
            return core::ptr::null_mut();
        };
        let cells = state_cells(state);
        let bits = flags as u32;
        if cells[DO_NOT_FLUSH] == 0 {
            cells[..DO_NOT_FLUSH].fill(0);
        }
        let stream = bits & STREAM != 0;
        cells[DO_NOT_FLUSH] = u8::from(stream);
        let mut out = Vec::with_capacity(bytes.len());
        let fatal = bits & FATAL != 0;
        if run(
            &mut cells[PENDING_LEN..BOM_SEEN],
            bytes,
            !stream,
            fatal,
            &mut out,
        )
        .is_err()
        {
            let mut msg = b"The encoded data was not valid for encoding ".to_vec();
            msg.extend_from_slice(name.as_bytes());
            msg.push(0);
            __torajs_throw_type_error(msg.as_ptr().cast());
            return core::ptr::null_mut();
        }
        let ignore_bom = bits & IGNORE_BOM != 0;
        if bom && !ignore_bom && cells[BOM_SEEN] == 0 && !out.is_empty() {
            cells[BOM_SEEN] = 1;
            if out.starts_with(&[0xEF, 0xBB, 0xBF]) {
                out.drain(..3);
            }
        }
        __torajs_str_alloc(out.as_ptr(), out.len() as i64)
    }
}

/// A UTF-16 decoder's step in byte order `endian`, its state in its
/// cells: which halves are pending, the lead byte, the lead surrogate's
/// two bytes.
fn utf16_step(
    endian: Endian,
    cells: &mut [u8],
    bytes: &[u8],
    last: bool,
    fatal: bool,
    out: &mut Vec<u8>,
) -> Result<(), DecodeError> {
    let mut d = Utf16Decoder::from_bytes([cells[0], cells[1], cells[2], cells[3]]);
    let r = d.decode(endian, bytes, last, fatal, out);
    cells[..4].copy_from_slice(&d.to_bytes());
    r
}

/// `decode` of a UTF-16LE decoder.
///
/// # Safety
/// As torajs-text-codec's `__torajs_text_decode`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_decode_utf_16le(
    input: AnyValue,
    state: AnyValue,
    flags: f64,
) -> *mut u8 {
    let step: Run<'_> = &mut |c, b, l, f, o| utf16_step(Endian::Little, c, b, l, f, o);
    unsafe { decode_framed(input, state, flags, "utf-16le", true, step) }
}

/// `decode` of a UTF-16BE decoder.
///
/// # Safety
/// As torajs-text-codec's `__torajs_text_decode`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_decode_utf_16be(
    input: AnyValue,
    state: AnyValue,
    flags: f64,
) -> *mut u8 {
    let step: Run<'_> = &mut |c, b, l, f, o| utf16_step(Endian::Big, c, b, l, f, o);
    unsafe { decode_framed(input, state, flags, "utf-16be", true, step) }
}

/// `decode` of an x-user-defined decoder.
///
/// # Safety
/// As torajs-text-codec's `__torajs_text_decode`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_decode_x_user_defined(
    input: AnyValue,
    state: AnyValue,
    flags: f64,
) -> *mut u8 {
    let step: Run<'_> = &mut |_, bytes, _, _, out| {
        single_byte::decode_x_user_defined(bytes, out);
        Ok(())
    };
    unsafe { decode_framed(input, state, flags, "x-user-defined", false, step) }
}

/// `decode` of a single-byte decoder over `index`.
///
/// # Safety
/// As torajs-text-codec's `__torajs_text_decode`.
unsafe fn decode_single_byte(
    input: AnyValue,
    state: AnyValue,
    flags: f64,
    index: &single_byte::Index,
    name: &str,
) -> *mut u8 {
    let step: Run<'_> =
        &mut |_, bytes, _, fatal, out| single_byte::decode(index, bytes, fatal, out);
    unsafe { decode_framed(input, state, flags, name, false, step) }
}

/// One kernel per single-byte index, named after its encoding
/// (ISO-8859-8-I decodes with ISO-8859-8's).
macro_rules! single_byte_kernels {
    ($($sym:ident $index:ident $name:literal;)*) => {$(
        #[doc = concat!("`decode` of a ", $name, " decoder.")]
        ///
        /// # Safety
        /// As torajs-text-codec's `__torajs_text_decode`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $sym(input: AnyValue, state: AnyValue, flags: f64) -> *mut u8 {
            unsafe { decode_single_byte(input, state, flags, &index::$index, $name) }
        }
    )*};
}

single_byte_kernels! {
    __torajs_text_decode_ibm866 IBM866 "ibm866";
    __torajs_text_decode_iso_8859_2 ISO_8859_2 "iso-8859-2";
    __torajs_text_decode_iso_8859_3 ISO_8859_3 "iso-8859-3";
    __torajs_text_decode_iso_8859_4 ISO_8859_4 "iso-8859-4";
    __torajs_text_decode_iso_8859_5 ISO_8859_5 "iso-8859-5";
    __torajs_text_decode_iso_8859_6 ISO_8859_6 "iso-8859-6";
    __torajs_text_decode_iso_8859_7 ISO_8859_7 "iso-8859-7";
    __torajs_text_decode_iso_8859_8 ISO_8859_8 "iso-8859-8";
    __torajs_text_decode_iso_8859_8_i ISO_8859_8 "iso-8859-8-i";
    __torajs_text_decode_iso_8859_10 ISO_8859_10 "iso-8859-10";
    __torajs_text_decode_iso_8859_13 ISO_8859_13 "iso-8859-13";
    __torajs_text_decode_iso_8859_14 ISO_8859_14 "iso-8859-14";
    __torajs_text_decode_iso_8859_15 ISO_8859_15 "iso-8859-15";
    __torajs_text_decode_iso_8859_16 ISO_8859_16 "iso-8859-16";
    __torajs_text_decode_koi8_r KOI8_R "koi8-r";
    __torajs_text_decode_koi8_u KOI8_U "koi8-u";
    __torajs_text_decode_macintosh MACINTOSH "macintosh";
    __torajs_text_decode_windows_874 WINDOWS_874 "windows-874";
    __torajs_text_decode_windows_1250 WINDOWS_1250 "windows-1250";
    __torajs_text_decode_windows_1251 WINDOWS_1251 "windows-1251";
    __torajs_text_decode_windows_1252 WINDOWS_1252 "windows-1252";
    __torajs_text_decode_windows_1253 WINDOWS_1253 "windows-1253";
    __torajs_text_decode_windows_1254 WINDOWS_1254 "windows-1254";
    __torajs_text_decode_windows_1255 WINDOWS_1255 "windows-1255";
    __torajs_text_decode_windows_1256 WINDOWS_1256 "windows-1256";
    __torajs_text_decode_windows_1257 WINDOWS_1257 "windows-1257";
    __torajs_text_decode_windows_1258 WINDOWS_1258 "windows-1258";
    __torajs_text_decode_x_mac_cyrillic X_MAC_CYRILLIC "x-mac-cyrillic";
}

/// Encoding §4.2 "get an encoding": the encoding's ordinal in the
/// standard's table, or -1 for failure.
///
/// # Safety
/// `label` is a live Str cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_label_index(label: *const c_void) -> i64 {
    let label = unsafe { StrWtf8::of(label) };
    Encoding::for_label(label.as_bytes()).map_or(-1, |e| i64::from(e as u8))
}

/// The name `TextDecoder.prototype.encoding` answers: the encoding's
/// name in ASCII lowercase.
fn lower_name(e: Encoding) -> ([u8; 14], usize) {
    let name = e.name().as_bytes();
    let mut buf = [0u8; 14];
    buf[..name.len()].copy_from_slice(name);
    buf.make_ascii_lowercase();
    (buf, name.len())
}

/// The lowercase name of the encoding `label` names, an owned Str.
///
/// # Safety
/// `label` is a live Str cell (borrowed) that names an encoding.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_encoding_name(label: *const c_void) -> *mut u8 {
    let label = unsafe { StrWtf8::of(label) };
    // SAFETY: the constructor asks only after the lookup accepted it
    let e = unsafe { Encoding::for_label(label.as_bytes()).unwrap_unchecked() };
    let (buf, len) = lower_name(e);
    unsafe { __torajs_str_alloc(buf.as_ptr(), len as i64) }
}

/// `decode` of a decoder whose encoding's ordinal is the seventh byte of
/// its state array, any the constructor accepts.
///
/// # Safety
/// As torajs-text-codec's `__torajs_text_decode`, over a seven-byte state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_text_decode_kind(
    input: AnyValue,
    state: AnyValue,
    flags: f64,
) -> *mut u8 {
    // SAFETY: the decoder's private array is never detached
    let (base, _) = unsafe { resolve(as_void_ptr(state)).unwrap_unchecked() };
    let e = Encoding::ALL[usize::from(unsafe { *base.add(6) })];
    let (buf, len) = lower_name(e);
    // SAFETY: an ASCII lowercase copy of an ASCII name
    let name = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
    unsafe {
        match e.family() {
            Family::SingleByte(index) => decode_single_byte(input, state, flags, index, name),
            Family::XUserDefined => __torajs_text_decode_x_user_defined(input, state, flags),
            Family::Utf16(endian) => {
                let step: Run<'_> = &mut |c, b, l, f, o| utf16_step(endian, c, b, l, f, o);
                decode_framed(input, state, flags, name, true, step)
            }
            Family::Utf8 => __torajs_text_decode(input, state, flags),
            // SAFETY: the constructor stores no other kind than these
            // and the multi-byte ones
            _ => cjk::decode_multi_byte(input, state, flags, e, name)
                .unwrap_or_else(|| core::hint::unreachable_unchecked()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowercase_names_fit() {
        for e in Encoding::ALL {
            let (buf, len) = lower_name(e);
            assert_eq!(&buf[..len], e.name().to_ascii_lowercase().as_bytes());
        }
    }
}
