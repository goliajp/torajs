//! The bodies of the five positional searches (`startsWith` /
//! `endsWith` / `indexOf` / `includes` / `lastIndexOf` with a position),
//! generic over how they read their operands ([`ArgRead`]). The plain
//! entries in `lookup_ffi` are the [`crate::arg_read::OwnedArg`]
//! instances; torajs-str-view instantiates them for substring views.

use crate::arg_read::ArgRead;
use crate::lookup::{
    align_haystack_needle, clamp_from_to_byte_off, index_of_with_stride, last_index_of_with_stride,
};

/// # Safety
///
/// `s` and `sub` must be live blocks of a layout `R` reads.
#[inline(always)]
pub unsafe fn starts_with_from_impl<R: ArgRead>(s: *const u8, sub: *const u8, pos: i64) -> i64 {
    let (ss, s_len, s_latin1) = unsafe { R::read_hay(s) };
    let (n_buf, n_len, n_latin1) = unsafe { R::read(s_latin1, sub) };
    let nn = n_buf.as_ref();
    if n_len == 0 {
        return 1;
    }
    let Some((haystack, needle, stride)) = align_haystack_needle(ss, s_latin1, nn, n_latin1) else {
        return 0;
    };
    let start = clamp_from_to_byte_off(pos, s_len, stride);
    if start + needle.len() > haystack.len() {
        return 0;
    }
    if &haystack[start..start + needle.len()] == needle.as_ref() {
        1
    } else {
        0
    }
}

/// # Safety
///
/// `s` and `sub` must be live blocks of a layout `R` reads.
#[inline(always)]
pub unsafe fn ends_with_from_impl<R: ArgRead>(s: *const u8, sub: *const u8, end: i64) -> i64 {
    let (ss, s_len, s_latin1) = unsafe { R::read_hay(s) };
    let (n_buf, n_len, n_latin1) = unsafe { R::read(s_latin1, sub) };
    let nn = n_buf.as_ref();
    if n_len == 0 {
        return 1;
    }
    let Some((haystack, needle, stride)) = align_haystack_needle(ss, s_latin1, nn, n_latin1) else {
        return 0;
    };
    let e_byte = clamp_from_to_byte_off(end, s_len, stride);
    if e_byte < needle.len() {
        return 0;
    }
    let off = e_byte - needle.len();
    if &haystack[off..e_byte] == needle.as_ref() {
        1
    } else {
        0
    }
}

/// # Safety
///
/// `s` and `sub` must be live blocks of a layout `R` reads.
#[inline(always)]
pub unsafe fn index_of_from_impl<R: ArgRead>(s: *const u8, sub: *const u8, from: i64) -> i64 {
    let (ss, s_len, s_latin1) = unsafe { R::read_hay(s) };
    let (n_buf, _n_len, n_latin1) = unsafe { R::read(s_latin1, sub) };
    let nn = n_buf.as_ref();
    if nn.is_empty() {
        return from.max(0).min(s_len as i64);
    }
    let Some((haystack, needle, stride)) = align_haystack_needle(ss, s_latin1, nn, n_latin1) else {
        return -1;
    };
    let start = clamp_from_to_byte_off(from, s_len, stride);
    match index_of_with_stride(haystack, needle.as_ref(), start, stride) {
        Some(byte_off) => (byte_off / stride) as i64,
        None => -1,
    }
}

/// # Safety
///
/// `s` and `sub` must be live blocks of a layout `R` reads.
#[inline(always)]
pub unsafe fn includes_from_impl<R: ArgRead>(s: *const u8, sub: *const u8, from: i64) -> i64 {
    let (ss, s_len, s_latin1) = unsafe { R::read_hay(s) };
    let (n_buf, _n_len, n_latin1) = unsafe { R::read(s_latin1, sub) };
    let nn = n_buf.as_ref();
    if nn.is_empty() {
        return 1;
    }
    let Some((haystack, needle, stride)) = align_haystack_needle(ss, s_latin1, nn, n_latin1) else {
        return 0;
    };
    let start = clamp_from_to_byte_off(from, s_len, stride);
    if index_of_with_stride(haystack, needle.as_ref(), start, stride).is_some() {
        1
    } else {
        0
    }
}

/// # Safety
///
/// `s` and `sub` must be live blocks of a layout `R` reads.
#[inline(always)]
pub unsafe fn last_index_of_from_impl<R: ArgRead>(s: *const u8, sub: *const u8, from: i64) -> i64 {
    let (ss, s_len, s_latin1) = unsafe { R::read_hay(s) };
    let (n_buf, _n_len, n_latin1) = unsafe { R::read(s_latin1, sub) };
    let nn = n_buf.as_ref();
    if nn.is_empty() {
        return from.max(0).min(s_len as i64);
    }
    let Some((haystack, needle, stride)) = align_haystack_needle(ss, s_latin1, nn, n_latin1) else {
        return -1;
    };
    let cap = clamp_from_to_byte_off(from, s_len, stride);
    match last_index_of_with_stride(haystack, needle.as_ref(), cap, stride) {
        Some(byte_off) => (byte_off / stride) as i64,
        None => -1,
    }
}
