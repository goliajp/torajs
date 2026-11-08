//! The kernels behind the global `URLSearchParams` class: one name or
//! value of `application/x-www-form-urlencoded` decoded or encoded,
//! and the inspect hook that prints an instance the way bun does.
//!
//! An instance keeps its name-value list as two string arrays (its
//! fields 0 and 1). An instance that belongs to a `URL` (its field 2,
//! the box holding the URL's href, is not null) reads the list from
//! the URL's query instead, which the arrays may not have caught up
//! with yet.

use core::ffi::c_void;

use torajs_abi::arr::{ARR_DATA_PTR_OFF, ARR_HEAD_OFF, ARR_LEN_OFF};
use torajs_abi::obj::FIELDS_OFF;
use torajs_url::form;

use crate::{Part, part};

/// One name or value of a form-urlencoded list, decoded.
pub fn decode(s: &str) -> String {
    form::decode(s.as_bytes())
}

/// One name or value, encoded as the form-urlencoded serializer does.
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    form::encode(&mut out, s);
    out
}

/// The list grouped as bun prints it: each name once, in the order it
/// first occurs, with every value it has.
pub fn grouped(pairs: Vec<(String, String)>) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (name, value) in pairs {
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some((_, values)) => values.push(value),
            None => out.push((name, vec![value])),
        }
    }
    out
}

/// The name-value list of the instance `cell`.
///
/// # Safety
/// `cell` is a live `URLSearchParams` instance.
pub(crate) unsafe fn list_of(cell: *const c_void) -> Vec<(String, String)> {
    let field = |i: usize| unsafe {
        cell.cast::<u8>()
            .add(FIELDS_OFF + 8 * i)
            .cast::<*const u8>()
            .read()
    };
    let href_box = field(2);
    // `undefined` in a class-typed field is null or the undefined cell
    let undefined = href_box.is_null()
        || unsafe {
            href_box
                .add(torajs_abi::HEADER_TAG_OFF)
                .cast::<u16>()
                .read()
        } == torajs_abi::Tag::Undefined as u16;
    if !undefined {
        let href = unsafe { crate::usv(href_box.add(FIELDS_OFF).cast::<*const u8>().read()) };
        return form::parse(part(&href, Part::Query).as_bytes());
    }
    // the instance's arrays are typed `string[]`
    let names = unsafe { strings(field(0)) }.unwrap_or_default();
    let values = unsafe { strings(field(1)) }.unwrap_or_default();
    names.into_iter().zip(values).collect()
}

/// The inspect hook: writes the block of the `URLSearchParams` instance
/// `cell` printed at the column `indent`, one row for each name, its
/// value a string, or an array of them for a name the list repeats.
pub(crate) unsafe extern "C" fn print_body(cell: *const c_void, indent: u32) {
    use crate::{
        __torajs_arr_alloc_any, __torajs_arr_push_any, __torajs_inspect_line_add,
        __torajs_inspect_line_reset, __torajs_print_anyv_inline_at, __torajs_value_drop_heap,
    };
    let groups = grouped(unsafe { list_of(cell) });
    if groups.is_empty() {
        unsafe { write(b"{}") };
        return;
    }
    unsafe {
        write(b"{\n");
        __torajs_inspect_line_reset(indent + 1);
        for (name, values) in groups {
            write(" ".repeat(indent as usize + 2).as_bytes());
            print_string(&name, indent + 2);
            write(b": ");
            __torajs_inspect_line_add(2);
            if let [value] = values.as_slice() {
                print_string(value, indent + 2);
            } else {
                let mut arr = __torajs_arr_alloc_any(values.len() as u64);
                for v in &values {
                    let cell = alloc(v);
                    arr = __torajs_arr_push_any(arr.cast(), ANY_HEAP, cell as u64);
                }
                __torajs_print_anyv_inline_at(arr as u64, indent + 2);
                __torajs_value_drop_heap(arr.cast());
            }
            write(b",\n");
            __torajs_inspect_line_add(1);
        }
        write(" ".repeat(indent as usize).as_bytes());
        write(b"}");
    }
}

/// The slot tag of a heap cell in an `any[]` array.
const ANY_HEAP: u64 = torajs_abi::AnySlotTag::Heap as u64;

/// Prints `s` as the value printer prints a string inside a value.
unsafe fn print_string(s: &str, indent: u32) {
    unsafe {
        let cell = alloc(s);
        crate::__torajs_print_anyv_inline_at(cell as u64, indent);
        crate::__torajs_value_drop_heap(cell.cast());
    }
}

unsafe fn alloc(s: &str) -> *mut u8 {
    unsafe { crate::__torajs_str_alloc(s.as_ptr(), s.len() as i64) }
}

unsafe fn write(bytes: &[u8]) {
    unsafe { crate::__torajs_io_write_out(bytes.as_ptr(), bytes.len() as u64) };
}

/// Why the pairs of a `string[][]` are not a name-value list.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PairsError {
    /// An element is not a pair (WebIDL's sequence of two strings).
    NotPair,
    /// An array holds dynamic values, which this reader does not walk.
    Dynamic,
}

/// The name-value list of the `string[][]` array cell `arr`, as
/// `new URLSearchParams(arr)` reads it.
///
/// # Safety
/// `arr` is a live array cell of string arrays.
pub(crate) unsafe fn pairs_of(arr: *const u8) -> Result<Vec<(String, String)>, PairsError> {
    let pairs = unsafe { slots(arr)? };
    let mut out = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let pair = unsafe { strings(pair as *const u8)? };
        let [name, value] = <[String; 2]>::try_from(pair).map_err(|_| PairsError::NotPair)?;
        out.push((name, value));
    }
    Ok(out)
}

/// The slots of the typed array cell `arr`.
unsafe fn slots(arr: *const u8) -> Result<Vec<u64>, PairsError> {
    unsafe {
        let flags = arr.add(torajs_abi::HEADER_FLAGS_OFF).cast::<u16>().read();
        if flags & torajs_abi::FLAG_ARR_ANY != 0 {
            return Err(PairsError::Dynamic);
        }
        let len = arr.add(ARR_LEN_OFF).cast::<u64>().read() as usize;
        let head = arr.add(ARR_HEAD_OFF).cast::<u32>().read() as usize;
        let data = arr.add(ARR_DATA_PTR_OFF).cast::<*const u64>().read();
        Ok((0..len).map(|i| data.add(head + i).read()).collect())
    }
}

/// The elements of the `string[]` array cell `arr`.
unsafe fn strings(arr: *const u8) -> Result<Vec<String>, PairsError> {
    let slots = unsafe { slots(arr)? };
    Ok(slots
        .into_iter()
        .map(|s| unsafe { crate::usv(s as *const u8) })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_values_decode_and_encode_one_at_a_time() {
        assert_eq!(decode("a+b%20c%3d=&"), "a b c==&");
        assert_eq!(decode("%FF"), "\u{fffd}");
        assert_eq!(decode(""), "");
        assert_eq!(encode("a b&c=é~"), "a+b%26c%3D%C3%A9%7E");
        assert_eq!(encode(""), "");
    }

    #[test]
    fn grouping_keeps_first_occurrence_order() {
        let pairs = form::parse(b"a=1&b=2&a=3&c");
        let g = grouped(pairs);
        let names: Vec<_> = g.iter().map(|(n, v)| (n.as_str(), v.len())).collect();
        assert_eq!(names, [("a", 2), ("b", 1), ("c", 1)]);
        assert_eq!(g[0].1, ["1", "3"]);
    }
}
