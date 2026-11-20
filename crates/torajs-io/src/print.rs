//! Primitive `console.log` printers — the entry points the lowering
//! emits for a typed `boolean` / integer / `number` argument.
//!
//! - `__torajs_print_bool(b)` — `"true\n"` or `"false\n"`.
//! - `__torajs_print_i64(n)` — base-10 decimal of `n` and `'\n'`,
//!   `i64::MIN` included (the magnitude is never negated).
//! - `__torajs_print_f64(d)` — forwards to `__torajs_print_f64_js`
//!   in torajs-num, the one ES Number::toString renderer (NaN,
//!   Infinity and signed zero included).
//!
//! The `_inline` twins drop the line end: they print one argument of
//! a multi-argument `console.log`, whose lowering writes the
//! separators and the line end itself. That family is what keeps a
//! typed multi-argument log off the any-value printer, which roots
//! every inspectable kind (98 KB on `console.log(1, 2)`).
//!
//! Every byte goes through [`__torajs_io_write_out`], the current
//! sink, so a `console.error(42)` bracketed by the lowering's sink
//! switch reaches stderr like every other type. A payload ending in
//! `'\n'` triggers the line flush.

use torajs_fmt::itoa::{ITOA_BUF_LEN, itoa_into};

use crate::sink::__torajs_io_write_out;

unsafe extern "C" {
    fn __torajs_print_f64_js(d: f64);
    fn __torajs_print_f64_js_inline(d: f64);
}

fn write_all(buf: &[u8]) {
    // SAFETY: `buf` is a live slice; single-threaded sink covenant.
    unsafe { __torajs_io_write_out(buf.as_ptr(), buf.len() as u64) };
}

/// `console.log(b)` for a typed `boolean`.
///
/// `b` is taken as a whole register and read as non-zero, the way a
/// branch on a boolean reads it: a Rust `bool` holding anything but
/// 0 or 1 is undefined behaviour, and its two readings (low bit at
/// speed, whole byte otherwise) would print different answers for
/// the same caller.
///
/// # Safety
/// No preconditions: `b` is passed by value. Unsafe for the uniform
/// extern signature of the runtime surface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_print_bool(b: i32) {
    let bytes: &[u8] = if b != 0 { b"true\n" } else { b"false\n" };
    write_all(bytes);
}

/// [`__torajs_print_bool`] without the line end.
///
/// # Safety
/// No preconditions, as [`__torajs_print_bool`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_print_bool_inline(b: i32) {
    let bytes: &[u8] = if b != 0 { b"true" } else { b"false" };
    write_all(bytes);
}

/// `console.log(n)` for an integer. The digits come from torajs-fmt's
/// [`itoa_into`], the one i64 formatter every print / join /
/// `String(n)` site shares. The entry is compiled for size: it is
/// bounded by the write behind it, and at speed LLVM unrolls the
/// digit loop into 1.5 KB of `__text` that every `console.log(int)`
/// program would carry.
///
/// # Safety
/// No preconditions: `n` is passed by value and rendered into an
/// on-stack buffer. Unsafe for the uniform extern signature of the
/// runtime surface.
#[unsafe(no_mangle)]
#[optimize(size)]
pub unsafe extern "C" fn __torajs_print_i64(n: i64) {
    let mut out = [0u8; I64_LINE_LEN];
    let len = render_i64_line(n, &mut out);
    write_all(&out[..len]);
}

/// [`__torajs_print_i64`] without the line end: the same rendered
/// line, minus its last byte.
///
/// # Safety
/// No preconditions, as [`__torajs_print_i64`].
#[unsafe(no_mangle)]
#[optimize(size)]
pub unsafe extern "C" fn __torajs_print_i64_inline(n: i64) {
    let mut out = [0u8; I64_LINE_LEN];
    let len = render_i64_line(n, &mut out);
    if let Some(digits) = out.get(..len.saturating_sub(1)) {
        write_all(digits);
    }
}

/// `"-9223372036854775808\n"` — the longest line `__torajs_print_i64`
/// writes.
const I64_LINE_LEN: usize = ITOA_BUF_LEN + 1;

/// Render `n` as `<decimal>\n` into the head of `out`; returns the
/// byte count.
fn render_i64_line(n: i64, out: &mut [u8; I64_LINE_LEN]) -> usize {
    let mut digits = [0u8; ITOA_BUF_LEN];
    let start = itoa_into(n, &mut digits);
    let len = ITOA_BUF_LEN - start;
    // Iterator forms, not range indexing: an indexed copy carries a
    // formatted panic path, and one of those in a runtime kernel
    // drags `core::fmt` into every program that links it.
    for (dst, &b) in out.iter_mut().zip(digits.iter().skip(start)) {
        *dst = b;
    }
    if let Some(nl) = out.get_mut(len) {
        *nl = b'\n';
    }
    len + 1
}

/// `console.log(d)` for a typed `number`.
///
/// # Safety
/// No preconditions: `d` is passed by value to the linked
/// `__torajs_print_f64_js`. Unsafe for the uniform extern signature
/// of the runtime surface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_print_f64(d: f64) {
    unsafe { __torajs_print_f64_js(d) }
}

/// [`__torajs_print_f64`] without the line end.
///
/// # Safety
/// No preconditions, as [`__torajs_print_f64`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_print_f64_inline(d: f64) {
    unsafe { __torajs_print_f64_js_inline(d) }
}

#[cfg(test)]
mod tests {
    // The entry points write to the current sink, so the tests drive
    // the pure renderer they share and pin the bytes it produces.
    use super::*;

    fn line(n: i64) -> ([u8; I64_LINE_LEN], usize) {
        let mut out = [0u8; I64_LINE_LEN];
        let len = render_i64_line(n, &mut out);
        (out, len)
    }

    fn assert_line(n: i64, want: &[u8]) {
        let (out, len) = line(n);
        assert_eq!(&out[..len], want);
    }

    /// `i64::MIN` has no positive counterpart, so the magnitude must
    /// be taken without negating. Also the longest line: 21 bytes.
    #[test]
    fn i64_min_does_not_overflow() {
        assert_line(i64::MIN, b"-9223372036854775808\n");
        assert_eq!(line(i64::MIN).1, 21);
    }

    #[test]
    fn i64_zero_emits_zero_newline() {
        assert_line(0, b"0\n");
    }

    #[test]
    fn i64_positive_and_negative_round_trip() {
        assert_line(4_277_891, b"4277891\n");
        assert_line(-7, b"-7\n");
        assert_line(i64::MAX, b"9223372036854775807\n");
    }
}
