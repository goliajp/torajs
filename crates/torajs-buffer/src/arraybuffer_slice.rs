//! §25.1.6.7 `ArrayBuffer.prototype.slice` (RFC
//! 20260823-typedarray-substrate 刀 1): the ArrayBuffer method that
//! copies a range of a buffer into a fresh one. Split from
//! `arraybuffer_ops.rs`, which keeps the methods that change a buffer.

use core::ffi::c_char;

use torajs_anyvalue::__torajs_anyv_box_pointer;
use torajs_anyvalue::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr, box_double};

use crate::arraybuffer::{NOT_RESIZABLE, allocate, byte_len, data_ptr, is_arraybuffer};
use crate::arraybuffer_immutable::{allocate_immutable, is_immutable};

unsafe extern "C" {
    /// torajs-anyvalue — §7.3.20 SpeciesConstructor, the constructor
    /// itself and owned (`buffer_species.rs`); `undefined` means "no
    /// species face", or "one that threw" when a throw is pending.
    fn __torajs_buffer_species_ctor(recv: AnyValue) -> AnyValue;
    /// torajs-anyvalue — `new callee(argv…)` for a runtime callee
    /// (`construct.rs`); answers the object, owned.
    fn __torajs_anyv_construct(callee: AnyValue, argv: *const u64, argc: i64) -> AnyValue;
    fn __torajs_anyv_rc_dec(v: AnyValue);
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_throw_range_error(msg: *const u8);
    fn __torajs_throw_check() -> i64;
    fn __torajs_anyv_to_number(v: AnyValue) -> f64;
}

/// §7.1.5 ToIntegerOrInfinity, as far as a byte offset can see it:
/// NaN is +0 and the infinities survive as themselves so the clamp
/// below can send them to the right end.
fn to_integer_or_infinity(n: f64) -> f64 {
    if n.is_nan() { 0.0 } else { n.trunc() }
}

/// The relative-index clamp both `slice` bounds use (§25.1.6.7
/// steps 6 and 8): negative counts from the end, and everything
/// lands inside `[0, len]`.
fn clamp_relative(rel: f64, len: i64) -> i64 {
    if rel < 0.0 {
        let from_end = len as f64 + rel;
        if from_end < 0.0 { 0 } else { from_end as i64 }
    } else if rel > len as f64 {
        len
    } else {
        rel as i64
    }
}

/// §25.1.6.7 `ArrayBuffer.prototype.slice(start, end)` — a fresh
/// fixed-length buffer holding the copied range.
///
/// **Boundary, recorded not hidden**: step 10 reads
/// `SpeciesConstructor(O, %ArrayBuffer%)`, so a subclass can hand
/// back a buffer of its own kind. This builds `%ArrayBuffer%`
/// directly; species dispatch arrives with the rest of `@@species`.
///
/// # Safety
/// `av`, `start` and `end` are live AnyValues.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arraybuffer_slice(
    av: AnyValue,
    start: AnyValue,
    end: AnyValue,
) -> AnyValue {
    if !is_arraybuffer(av) {
        unsafe {
            __torajs_throw_type_error(
                c"ArrayBuffer.prototype.slice called on incompatible receiver".as_ptr(),
            )
        };
        return VALUE_UNDEFINED;
    }
    unsafe {
        let ptr = as_void_ptr(av);
        if data_ptr(ptr).is_null() {
            __torajs_throw_type_error(c"ArrayBuffer.prototype.slice: buffer is detached".as_ptr());
            return VALUE_UNDEFINED;
        }
        let len = byte_len(ptr);
        let first = {
            let n = __torajs_anyv_to_number(start);
            if __torajs_throw_check() != 0 {
                return VALUE_UNDEFINED;
            }
            clamp_relative(to_integer_or_infinity(n), len)
        };
        let last = if end == VALUE_UNDEFINED {
            len
        } else {
            let n = __torajs_anyv_to_number(end);
            if __torajs_throw_check() != 0 {
                return VALUE_UNDEFINED;
            }
            clamp_relative(to_integer_or_infinity(n), len)
        };
        // §25.1.6.7 — newLen is fixed by the two clamps above, and it
        // is the argument Construct receives, so it is computed before
        // the species face is read (which can run user code).
        let new_len = (last - first).max(0);
        let product = slice_product(av, new_len);
        if product == VALUE_UNDEFINED {
            return VALUE_UNDEFINED;
        }
        // Both the coercions AND the species constructor can run user
        // code, so the SOURCE may have been detached (or shrunk) since
        // its length was read. This sits after the Construct for that
        // reason — the spec rechecks O here, not earlier.
        let src = data_ptr(ptr);
        if src.is_null() {
            __torajs_anyv_rc_dec(product);
            __torajs_throw_type_error(c"ArrayBuffer.prototype.slice: buffer is detached".as_ptr());
            return VALUE_UNDEFINED;
        }
        let copy = new_len.min((byte_len(ptr) - first).max(0));
        if copy > 0 {
            core::ptr::copy_nonoverlapping(
                src.add(first as usize),
                data_ptr(as_void_ptr(product)),
                copy as usize,
            );
        }
        product
    }
}

/// §25.1.6.7 — what `slice` copies its bytes INTO:
/// `Construct(SpeciesConstructor(O, %ArrayBuffer%), « 𝔽(newLen) »)`,
/// or a plain %ArrayBuffer% when there is no species face.
///
/// `undefined` on every failure, throw already raised, so the caller
/// returns it as its own completion.
///
/// The five checks after Construct are the spec's, and test262 has a
/// case behind each: a product that is not an ArrayBuffer, one that
/// came back already detached, one that is immutable (the
/// immutable-arraybuffer proposal's step: `slice` has to write the
/// copy into it), the SOURCE handed back as its own slice, and one
/// too small to hold `newLen` bytes.
///
/// # Safety
/// `av` is a live ArrayBuffer AnyValue.
unsafe fn slice_product(av: AnyValue, new_len: i64) -> AnyValue {
    unsafe {
        let ctor = __torajs_buffer_species_ctor(av);
        if __torajs_throw_check() != 0 {
            return VALUE_UNDEFINED;
        }
        if ctor == VALUE_UNDEFINED {
            let cell = allocate(new_len, NOT_RESIZABLE);
            if cell.is_null() {
                __torajs_throw_range_error(c"ArrayBuffer allocation failed".as_ptr().cast());
                return VALUE_UNDEFINED;
            }
            return __torajs_anyv_box_pointer(cell);
        }
        let argv = [box_double(new_len as f64)];
        let product = __torajs_anyv_construct(ctor, argv.as_ptr(), 1);
        __torajs_anyv_rc_dec(ctor);
        if __torajs_throw_check() != 0 {
            __torajs_anyv_rc_dec(product);
            return VALUE_UNDEFINED;
        }
        let refused = if !is_arraybuffer(product) {
            Some(c"ArrayBuffer.prototype.slice: species constructor did not return an ArrayBuffer")
        } else if data_ptr(as_void_ptr(product)).is_null() {
            Some(c"ArrayBuffer.prototype.slice: species constructor returned a detached buffer")
        } else if is_immutable(as_void_ptr(product)) {
            Some(c"ArrayBuffer.prototype.slice: species constructor returned an immutable buffer")
        } else if product == av {
            Some(c"ArrayBuffer.prototype.slice: species constructor returned the source buffer")
        } else if byte_len(as_void_ptr(product)) < new_len {
            Some(c"ArrayBuffer.prototype.slice: species constructor returned too small a buffer")
        } else {
            None
        };
        if let Some(msg) = refused {
            __torajs_anyv_rc_dec(product);
            __torajs_throw_type_error(msg.as_ptr());
            return VALUE_UNDEFINED;
        }
        product
    }
}

/// `ArrayBuffer.prototype.sliceToImmutable(start, end)`
/// (immutable-arraybuffer proposal) — a fresh immutable buffer holding
/// the copied range; there is no species step.
///
/// The bounds coerce first and can run user code, so the detached
/// check is made again after them, and a source that shrank below the
/// range end in the meantime is a RangeError rather than a short copy.
///
/// # Safety
/// `av`, `start` and `end` are live AnyValues.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arraybuffer_slice_to_immutable(
    av: AnyValue,
    start: AnyValue,
    end: AnyValue,
) -> AnyValue {
    if !is_arraybuffer(av) {
        unsafe {
            __torajs_throw_type_error(
                c"ArrayBuffer.prototype.sliceToImmutable called on incompatible receiver".as_ptr(),
            )
        };
        return VALUE_UNDEFINED;
    }
    unsafe {
        let ptr = as_void_ptr(av);
        if data_ptr(ptr).is_null() {
            __torajs_throw_type_error(
                c"ArrayBuffer.prototype.sliceToImmutable: buffer is detached".as_ptr(),
            );
            return VALUE_UNDEFINED;
        }
        let len = byte_len(ptr);
        let n = __torajs_anyv_to_number(start);
        if __torajs_throw_check() != 0 {
            return VALUE_UNDEFINED;
        }
        let first = clamp_relative(to_integer_or_infinity(n), len);
        let last = if end == VALUE_UNDEFINED {
            len
        } else {
            let n = __torajs_anyv_to_number(end);
            if __torajs_throw_check() != 0 {
                return VALUE_UNDEFINED;
            }
            clamp_relative(to_integer_or_infinity(n), len)
        };
        let new_len = (last - first).max(0);
        let src = data_ptr(ptr);
        if src.is_null() {
            __torajs_throw_type_error(
                c"ArrayBuffer.prototype.sliceToImmutable: buffer is detached".as_ptr(),
            );
            return VALUE_UNDEFINED;
        }
        if byte_len(ptr) < last {
            __torajs_throw_range_error(
                c"ArrayBuffer.prototype.sliceToImmutable: buffer shrank below the range end"
                    .as_ptr()
                    .cast(),
            );
            return VALUE_UNDEFINED;
        }
        let cell = allocate_immutable(new_len, src.add(first as usize), new_len);
        if cell.is_null() {
            __torajs_throw_range_error(c"ArrayBuffer allocation failed".as_ptr().cast());
            return VALUE_UNDEFINED;
        }
        __torajs_anyv_box_pointer(cell)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_counts_from_the_end_and_stays_in_range() {
        assert_eq!(clamp_relative(-2.0, 8), 6);
        assert_eq!(clamp_relative(-99.0, 8), 0);
        assert_eq!(clamp_relative(3.0, 8), 3);
        assert_eq!(clamp_relative(99.0, 8), 8);
        assert_eq!(clamp_relative(f64::INFINITY, 8), 8);
        assert_eq!(clamp_relative(f64::NEG_INFINITY, 8), 0);
    }

    #[test]
    fn nan_is_zero_and_truncation_is_toward_zero() {
        assert_eq!(to_integer_or_infinity(f64::NAN), 0.0);
        assert_eq!(to_integer_or_infinity(-3.9), -3.0);
        assert_eq!(to_integer_or_infinity(3.9), 3.0);
    }
}
