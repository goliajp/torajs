//! What a console method prints for an instance of the injected `Blob`
//! and `File` classes, in bun's form: the size after the class name,
//! then a block of the rows that are not empty (a file's `name` always,
//! its `type` and a blob's when not empty, a file's `lastModified` when
//! not 0). Strings print between double quotes as they are, with
//! nothing escaped.
//!
//! The size is bun's: `0 KB` for nothing, the byte count below 512,
//! and otherwise the count over a power of 1000 chosen by the bit
//! length (the floor of its base-2 logarithm over 9), with one decimal
//! when the quotient is within 0.1 of its integer part and two
//! otherwise, rounded half up on its shortest decimal spelling.
//!
//! `__torajs_blob_inspect_install(class_tag, file)` adds the hook for
//! one class tag; the instance's first fields are the ones the classes
//! declare first, in [`Field`] order.
//!
//! The archive is its own: only a program that names the install links
//! it, and the struct printer's archive keeps its bytes.

use core::ffi::c_void;

/// An inspect hook: writes the block of `cell`, printed at `indent`.
type Body = unsafe extern "C" fn(cell: *const c_void, indent: u32);

#[cfg(not(test))]
unsafe extern "C" {
    fn __torajs_struct_inspect_hook_add(class_tag: u32, body: Body, cut: *const u8, cut_len: usize);
    fn __torajs_struct_layout_lookup(class_tag: u32) -> *const c_void;
    fn __torajs_struct_field_info(layout: *const c_void, idx: u32) -> FieldInfo;
    fn __torajs_typedarray_length(av: u64) -> i64;
    fn __torajs_anyv_to_number(v: u64) -> f64;
    fn __torajs_anyv_box_from_pair(tag: i64, value: i64) -> u64;
    fn __torajs_str_wtf8_into(s: *const u8, buf: *mut u8, cap: u32) -> u32;
    fn __torajs_io_write_out(buf: *const u8, len: u64);
}

#[cfg(test)]
mod stubs;
#[cfg(test)]
use stubs::*;

/// A field slot's coarse type tag for a `number` (raw f64 bits) and an
/// `any` (a NaN-boxed value); every other tag the printer reads is a
/// heap cell.
const SLOT_F64: u8 = 2;
const SLOT_ANY: u8 = 0;
/// The `(tag, value)` pair tag of a heap cell.
const PAIR_HEAP: i64 = 4;

/// Mirrors `torajs-structmeta::FieldInfo`.
#[repr(C)]
struct FieldInfo {
    field_byte_offset: u32,
    type_tag: u8,
}

/// The layout index of each field the printer reads.
#[derive(Clone, Copy)]
enum Field {
    Type = 0,
    Bytes = 1,
    Name = 2,
    LastModified = 3,
}

/// What the printer shows of one instance.
struct Shown {
    size: u64,
    rows: Vec<(&'static str, Vec<u8>)>,
}

impl Shown {
    /// The text after the class name, the instance printed at the
    /// column `indent`.
    fn text(&self, indent: usize) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(b'(');
        out.extend_from_slice(size_text(self.size).as_bytes());
        out.push(b')');
        if self.rows.is_empty() {
            return out;
        }
        out.extend_from_slice(b" {\n");
        for (i, (name, value)) in self.rows.iter().enumerate() {
            if i > 0 {
                out.extend_from_slice(b",\n");
            }
            out.resize(out.len() + indent + 2, b' ');
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(b": ");
            out.extend_from_slice(value);
        }
        out.push(b'\n');
        out.resize(out.len() + indent, b' ');
        out.push(b'}');
        out
    }
}

fn quoted(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() + 2);
    out.push(b'"');
    out.extend_from_slice(s);
    out.push(b'"');
    out
}

/// bun's size text of `n` bytes.
fn size_text(n: u64) -> String {
    const MAGNITUDES: &[u8] = b" KMGTPEZY";
    if n == 0 {
        return "0 KB".to_string();
    }
    if n < 512 {
        return format!("{n} bytes");
    }
    let magnitude = ((n.ilog2() / 9) as usize).min(MAGNITUDES.len() - 1);
    let v = n as f64 / 1000f64.powi(magnitude as i32);
    let places = if (v - v.trunc()).abs() <= 0.1 { 1 } else { 2 };
    let suffix = MAGNITUDES[magnitude] as char;
    format!("{} {suffix}B", round_half_up(v, places))
}

/// `v` with `places` decimals, rounded half up on its shortest decimal
/// spelling (which has no exponent for the values [`size_text`] has).
fn round_half_up(v: f64, places: usize) -> String {
    let shortest = format!("{v}");
    let (int, frac) = shortest.split_once('.').unwrap_or((&shortest, ""));
    let mut digits: Vec<u8> = int.bytes().collect();
    let kept = frac.bytes().chain(core::iter::repeat(b'0'));
    digits.extend(kept.take(places));
    if frac.as_bytes().get(places).is_some_and(|&d| d >= b'5') {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let point = digits.len() - places;
    let mut out = String::from_utf8(digits[..point].to_vec()).expect("ascii digits");
    out.push('.');
    out.push_str(core::str::from_utf8(&digits[point..]).expect("ascii digits"));
    out
}

/// The raw slot of `field` in the `Tag::Obj` cell `cell`, and its
/// coarse type tag.
///
/// # Safety
/// `cell` is a live instance of a class with that field.
unsafe fn slot(cell: *const c_void, field: Field) -> (u8, u64) {
    let class_tag = unsafe {
        cell.cast::<u8>()
            .add(torajs_abi::obj::CLASS_TAG_OFF)
            .cast::<u32>()
            .read()
    };
    let layout = unsafe { __torajs_struct_layout_lookup(class_tag) };
    let info = unsafe { __torajs_struct_field_info(layout, field as u32) };
    let raw = unsafe {
        cell.cast::<u8>()
            .add(info.field_byte_offset as usize)
            .cast::<u64>()
            .read()
    };
    (info.type_tag, raw)
}

/// The WTF-8 spelling of the string in `field`.
///
/// # Safety
/// As [`slot`], the field holding a string.
unsafe fn string(cell: *const c_void, field: Field) -> Vec<u8> {
    let (_, raw) = unsafe { slot(cell, field) };
    let s = raw as *const u8;
    let len = unsafe { __torajs_str_wtf8_into(s, core::ptr::null_mut(), 0) };
    let mut out = vec![0u8; len as usize];
    unsafe { __torajs_str_wtf8_into(s, out.as_mut_ptr(), len) };
    out
}

/// The number in `field`.
///
/// # Safety
/// As [`slot`], the field holding a number.
unsafe fn number(cell: *const c_void, field: Field) -> f64 {
    match unsafe { slot(cell, field) } {
        (SLOT_F64, raw) => f64::from_bits(raw),
        (tag, raw) => {
            debug_assert_eq!(tag, SLOT_ANY);
            unsafe { __torajs_anyv_to_number(raw) }
        }
    }
}

/// # Safety
/// As [`slot`].
unsafe fn shown(cell: *const c_void, file: bool) -> Shown {
    let (_, raw) = unsafe { slot(cell, Field::Bytes) };
    // a borrowed box: the instance keeps its stake on the array
    let bytes = unsafe { __torajs_anyv_box_from_pair(PAIR_HEAP, raw as i64) };
    let size = unsafe { __torajs_typedarray_length(bytes) } as u64;
    let mut rows = Vec::new();
    if file {
        rows.push(("name", quoted(&unsafe { string(cell, Field::Name) })));
    }
    let ty = unsafe { string(cell, Field::Type) };
    if !ty.is_empty() {
        rows.push(("type", quoted(&ty)));
    }
    if file {
        let modified = unsafe { number(cell, Field::LastModified) };
        if modified != 0.0 {
            rows.push(("lastModified", format!("{modified}").into_bytes()));
        }
    }
    Shown { size, rows }
}

unsafe fn print(cell: *const c_void, indent: u32, file: bool) {
    let text = unsafe { shown(cell, file) }.text(indent as usize);
    unsafe { __torajs_io_write_out(text.as_ptr(), text.len() as u64) };
}

unsafe extern "C" fn print_blob(cell: *const c_void, indent: u32) {
    unsafe { print(cell, indent, false) };
}

unsafe extern "C" fn print_file(cell: *const c_void, indent: u32) {
    unsafe { print(cell, indent, true) };
}

/// Add the inspect hook for the class `class_tag`: a `File` (or a
/// subclass of it) when `file` is 1, a `Blob` otherwise.
///
/// # Safety
/// The printer's hook registry must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_blob_inspect_install(class_tag: i64, file: i64) {
    let body: Body = if file != 0 { print_file } else { print_blob };
    unsafe { __torajs_struct_inspect_hook_add(class_tag as u32, body, core::ptr::null(), 0) };
}

#[cfg(test)]
mod tests {
    use super::{Shown, size_text};

    #[test]
    fn sizes_read_as_bun_prints_them() {
        let cases = [
            (0, "0 KB"),
            (1, "1 bytes"),
            (511, "511 bytes"),
            (512, "0.51 KB"),
            (600, "0.60 KB"),
            (999, "1.00 KB"),
            (1000, "1.0 KB"),
            (1023, "1.0 KB"),
            (1536, "1.54 KB"),
            (2995, "3.00 KB"),
            (10240, "10.24 KB"),
            (999_999, "1.00 MB"),
            (1_048_575, "1.0 MB"),
            (1_572_864, "1.57 MB"),
            (1_073_741_824, "1.1 GB"),
        ];
        for (n, text) in cases {
            assert_eq!(size_text(n), text, "{n}");
        }
    }

    #[test]
    fn the_block_holds_the_rows_at_the_instance_column() {
        let bare = Shown {
            size: 2,
            rows: Vec::new(),
        };
        assert_eq!(bare.text(4), b"(2 bytes)");
        let file = Shown {
            size: 3,
            rows: vec![("name", b"\"a\"".to_vec()), ("lastModified", b"5".to_vec())],
        };
        let text = "(3 bytes) {\n    name: \"a\",\n    lastModified: 5\n  }";
        assert_eq!(file.text(2), text.as_bytes());
    }
}
