//! The bodies of `replace` / `replaceAll` with a string pattern, a
//! string replacement or a callback, generic over how they read their
//! operands ([`ArgRead`]). The plain entries in [`super::replace`] and
//! [`super::replace_fn`] are the [`crate::arg_read::OwnedArg`]
//! instances; torajs-str-view instantiates them for substring views.

use super::replace::{
    PayloadBuf, alloc_str_copy, build_result_with, coerce_payload,
    count_non_overlapping_with_stride, find_first_with_stride, replace_all_into_with_stride,
    splice_into, str_view,
};
use super::replace_subst::{
    expand_str_replacement, replace_all_with_substitution, template_has_dollar,
};
use crate::arg_read::ArgRead;
use crate::max_len::__torajs_str_too_long;
use alloc::vec::Vec;
use core::ffi::c_void;

use super::replace_fn::invoke_cb;

unsafe extern "C" {
    fn __torajs_str_drop(p: *mut c_void);
}

/// # Safety
/// `s`, `needle` and `repl` must be live blocks of a layout `R` reads.
#[inline(always)]
pub unsafe fn replace_impl<R: ArgRead>(
    s: *const u8,
    needle: *const u8,
    repl: *const u8,
) -> *mut u8 {
    let (s_payload, _, s_latin1) = unsafe { R::read_hay(s) };
    let (n_buf, n_len_cu, n_latin1) = unsafe { R::read(s_latin1, needle) };
    let n_payload = n_buf.as_ref();
    let (r_payload, _, r_latin1) = unsafe { R::read_hay(repl) };
    // Canonical short-circuit: a UTF-16 needle cannot occur inside
    // a Latin-1 haystack (the needle's codepoint > 0xFF can't
    // appear). Return a fresh copy of `s` under its own encoding,
    // *except* the empty-needle insert-at-0 case which still has
    // to splice `repl` at the front under the widest of the two
    // input encodings.
    if s_latin1 && !n_latin1 && n_len_cu != 0 {
        return alloc_str_copy(s_payload, s_latin1);
    }

    // Result encoding = widest of the three operands.
    let out_latin1 = s_latin1 && n_latin1 && r_latin1;
    let stride: u32 = if out_latin1 { 1 } else { 2 };
    let s_buf = coerce_payload(s_payload, s_latin1, out_latin1);
    let n_buf = coerce_payload(n_payload, n_latin1, out_latin1);
    let r_buf = coerce_payload(r_payload, r_latin1, out_latin1);
    let s_bytes = s_buf.as_ref();
    let n_bytes = n_buf.as_ref();
    let r_bytes = r_buf.as_ref();

    let Some(found) = find_first_with_stride(s_bytes, n_bytes, stride as usize) else {
        return alloc_str_copy(s_payload, s_latin1);
    };

    let pre = &s_bytes[..found];
    let post = &s_bytes[found + n_bytes.len()..];
    // ES §22.1.3.18.5 GetSubstitution — when the template contains
    // `$`, expand per-match into a temporary Vec then splice. Common
    // dollar-free templates skip this entirely.
    if template_has_dollar(r_bytes, stride as usize) {
        let mut expanded = Vec::with_capacity(r_bytes.len());
        if !expand_str_replacement(r_bytes, n_bytes, pre, post, stride as usize, &mut expanded) {
            return unsafe { __torajs_str_too_long() };
        }
        let total_byte_cnt = pre.len() + expanded.len() + post.len();
        return build_result_with(total_byte_cnt, out_latin1, |dst| {
            splice_into(dst, pre, &expanded, post);
        });
    }
    let total_byte_cnt = s_bytes.len() + r_bytes.len() - n_bytes.len();
    build_result_with(total_byte_cnt, out_latin1, |dst| {
        splice_into(dst, pre, r_bytes, post);
    })
}

/// # Safety
/// `s`, `needle` and `repl` must be live blocks of a layout `R` reads.
#[inline(always)]
pub unsafe fn replace_all_impl<R: ArgRead>(
    s: *const u8,
    needle: *const u8,
    repl: *const u8,
) -> *mut u8 {
    let (s_payload, s_len_cu, s_latin1) = unsafe { R::read_hay(s) };
    let (n_buf, n_len_cu, n_latin1) = unsafe { R::read(s_latin1, needle) };
    let n_payload = n_buf.as_ref();
    let (r_payload, r_len_cu, r_latin1) = unsafe { R::read_hay(repl) };
    if n_len_cu == 0 {
        // S171 — ES §22.1.3.20 empty-needle interleave path:
        // emit `r + (c + r)*` for each code unit `c` of `s`.
        // Empty `r` collapses to just `s_payload` (no-op insertions).
        if r_len_cu == 0 {
            return alloc_str_copy(s_payload, s_latin1);
        }
        let out_latin1 = s_latin1 && r_latin1;
        let stride: u32 = if out_latin1 { 1 } else { 2 };
        let s_buf = coerce_payload(s_payload, s_latin1, out_latin1);
        let r_buf = coerce_payload(r_payload, r_latin1, out_latin1);
        let s_bytes = s_buf.as_ref();
        let r_bytes = r_buf.as_ref();
        // both lengths under 2^31: the product cannot pass a usize
        let total_cu = (s_len_cu as usize + 1) * r_len_cu as usize + s_len_cu as usize;
        let total_byte_cnt = total_cu * stride as usize;
        return build_result_with(total_byte_cnt, out_latin1, |dst| {
            let stride_us = stride as usize;
            let r_byte_len = r_bytes.len();
            let mut off = 0;
            dst[off..off + r_byte_len].copy_from_slice(r_bytes);
            off += r_byte_len;
            for i in 0..s_len_cu as usize {
                let s_off = i * stride_us;
                dst[off..off + stride_us].copy_from_slice(&s_bytes[s_off..s_off + stride_us]);
                off += stride_us;
                dst[off..off + r_byte_len].copy_from_slice(r_bytes);
                off += r_byte_len;
            }
        });
    }

    // Latin-1 haystack + UTF-16 needle ⇒ no match; canonical short
    // circuit returns a fresh copy of `s`.
    if s_latin1 && !n_latin1 {
        return alloc_str_copy(s_payload, s_latin1);
    }

    let out_latin1 = s_latin1 && n_latin1 && r_latin1;
    let stride: u32 = if out_latin1 { 1 } else { 2 };
    let s_buf = coerce_payload(s_payload, s_latin1, out_latin1);
    let n_buf = coerce_payload(n_payload, n_latin1, out_latin1);
    let r_buf = coerce_payload(r_payload, r_latin1, out_latin1);
    let s_bytes = s_buf.as_ref();
    let n_bytes = n_buf.as_ref();
    let r_bytes = r_buf.as_ref();

    let hits = count_non_overlapping_with_stride(s_bytes, n_bytes, stride as usize);
    if hits == 0 {
        return alloc_str_copy(s_payload, s_latin1);
    }

    // ES §22.1.3.18.5 GetSubstitution — `$` substitution is per-match
    // (`` $` `` / `$'` depend on each match's position), so we build
    // the result into a Vec first and copy it into the alloc. Common
    // dollar-free templates skip this and stay on the existing zero-
    // allocation fast path.
    if template_has_dollar(r_bytes, stride as usize) {
        let Some(expanded) =
            replace_all_with_substitution(s_bytes, n_bytes, r_bytes, stride as usize)
        else {
            return unsafe { __torajs_str_too_long() };
        };
        return build_result_with(expanded.len(), out_latin1, |dst| {
            dst.copy_from_slice(&expanded);
        });
    }

    // `hits * r_bytes.len()` is under 2^31 * 2^32: no wrap
    let total_byte_cnt = s_bytes.len() + (hits * r_bytes.len()) - (hits * n_bytes.len());
    build_result_with(total_byte_cnt, out_latin1, |dst| {
        replace_all_into_with_stride(s_bytes, n_bytes, r_bytes, dst, stride as usize);
    })
}

/// Shared walk: find matches of `needle` in `s`, invoke the cb per
/// match, splice `ToString(ret)` in place of the matched span.
/// `global=false` stops after the first match (replace);
/// `global=true` walks every non-overlapping match (replaceAll,
/// empty-needle inserts at every position per §22.1.3.19).
///
/// # Safety
/// As [`__torajs_str_replace_fn`]; `needle` a block `R` reads.
pub unsafe fn replace_fn_inner<R: ArgRead>(
    s: *const c_void,
    needle: *const c_void,
    closure: *mut c_void,
    global: bool,
) -> *mut c_void {
    let (s_payload, _, s_latin1) = unsafe { str_view(s as *const u8) };
    let (n_buf, n_len_cu, n_latin1) = unsafe { R::read(s_latin1, needle as *const u8) };
    let n_payload = n_buf.as_ref();

    // A UTF-16 needle can't occur inside a Latin-1 haystack (except
    // the empty-needle insert case) — mirror __torajs_str_replace.
    if s_latin1 && !n_latin1 && n_len_cu != 0 {
        return alloc_str_copy(s_payload, s_latin1) as *mut c_void;
    }

    // Normalize haystack + needle to a common search encoding.
    let search_latin1 = s_latin1 && n_latin1;
    let stride: usize = if search_latin1 { 1 } else { 2 };
    let s_buf = coerce_payload(s_payload, s_latin1, search_latin1);
    let n_buf = coerce_payload(n_payload, n_latin1, search_latin1);
    let s_bytes = s_buf.as_ref();
    let n_bytes = n_buf.as_ref();
    let n_len = n_bytes.len();

    // Collect (byte_start, repl Str) pairs in search encoding.
    let mut hits: Vec<(usize, *mut c_void)> = Vec::new();
    let mut all_repl_latin1 = true;
    let mut pos = 0usize;
    while pos <= s_bytes.len() {
        let Some(rel) = find_first_with_stride(&s_bytes[pos..], n_bytes, stride) else {
            break;
        };
        let found = pos + rel;
        let matched = alloc_str_copy(&s_bytes[found..found + n_len], search_latin1);
        let r = unsafe { invoke_cb(closure, matched as *mut c_void, (found / stride) as i64, s) };
        if r.is_null() {
            // Pending throw — drop collected repls, hand back a
            // placeholder copy the caller's throw-check discards.
            for (_, rp) in &hits {
                unsafe { __torajs_str_drop(*rp) };
            }
            return alloc_str_copy(s_payload, s_latin1) as *mut c_void;
        }
        let (_, _, r_latin1) = unsafe { str_view(r as *const u8) };
        all_repl_latin1 &= r_latin1;
        hits.push((found, r));
        if !global {
            break;
        }
        // Advance past the match; an empty needle steps one code
        // unit so every position (incl. end-of-string) matches once.
        pos = found + if n_len == 0 { stride } else { n_len };
    }
    if hits.is_empty() {
        return alloc_str_copy(s_payload, s_latin1) as *mut c_void;
    }

    // Result encoding = widest of haystack + every replacement.
    let out_latin1 = search_latin1 && all_repl_latin1;
    let widen = |b: usize| {
        if search_latin1 == out_latin1 {
            b
        } else {
            b * 2
        }
    };
    let s_out = coerce_payload(s_bytes, search_latin1, out_latin1);
    let s_out = s_out.as_ref();

    let mut total = 0usize;
    let mut r_bufs: Vec<PayloadBuf<'_>> = Vec::with_capacity(hits.len());
    for (_, r) in &hits {
        let (r_payload, _, r_latin1) = unsafe { str_view(*r as *const u8) };
        let rb = coerce_payload(r_payload, r_latin1, out_latin1);
        total += rb.as_ref().len();
        r_bufs.push(rb);
    }
    total += s_out.len() - hits.len() * widen(n_len);

    let result = build_result_with(total, out_latin1, |dst| {
        let mut src_i = 0usize;
        let mut dst_i = 0usize;
        for ((found, _), rb) in hits.iter().zip(r_bufs.iter()) {
            let f = widen(*found);
            let pre = &s_out[src_i..f];
            let rb = rb.as_ref();
            splice_into(&mut dst[dst_i..dst_i + pre.len() + rb.len()], pre, rb, &[]);
            dst_i += pre.len() + rb.len();
            src_i = f + widen(n_len);
        }
        dst[dst_i..].copy_from_slice(&s_out[src_i..]);
    });
    for (_, r) in &hits {
        unsafe { __torajs_str_drop(*r) };
    }
    result as *mut c_void
}
