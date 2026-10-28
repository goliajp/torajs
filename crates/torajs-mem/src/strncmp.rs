//! `strncmp(a, b, n) -> i32` — compare at most `n` bytes of two
//! NUL-terminated C strings.
//!
//! Only the static Linux target defines it under its libc name (the
//! fatal-error reporter compares a message prefix with it); the
//! Mach-O build takes libSystem's.

use core::ffi::c_char;

/// `strncmp(a, b, n)`: the difference of the first pair of bytes, read
/// as `unsigned char`, that differ within the first `n`, stopping
/// after a NUL both share; 0 when none do.
///
/// # Safety
///
/// `a` and `b` are readable up to their NUL or `n` bytes, whichever
/// comes first.
#[cfg_attr(
    all(target_os = "linux", target_env = "musl", torajs_panic_runtime_active),
    unsafe(no_mangle)
)]
pub unsafe extern "C" fn strncmp(a: *const c_char, b: *const c_char, n: usize) -> i32 {
    let (a, b) = (a.cast::<u8>(), b.cast::<u8>());
    for i in 0..n {
        // SAFETY: caller covenant — both readable through byte i, since
        // neither ended before it
        let (x, y) = unsafe { (*a.add(i), *b.add(i)) };
        if x != y || x == 0 {
            return i32::from(x) - i32::from(y);
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::strncmp;

    fn cmp(a: &[u8], b: &[u8], n: usize) -> i32 {
        unsafe { strncmp(a.as_ptr().cast(), b.as_ptr().cast(), n) }
    }

    #[test]
    fn equal_within_n() {
        assert_eq!(cmp(b"abcX\0", b"abcY\0", 3), 0);
        assert_eq!(cmp(b"abc\0", b"abc\0", 10), 0);
        assert_eq!(cmp(b"a\0", b"b\0", 0), 0);
    }

    #[test]
    fn first_difference_decides_as_unsigned() {
        assert!(cmp(b"abc\0", b"abd\0", 3) < 0);
        assert!(cmp(b"ab\xff\0", b"ab\x01\0", 3) > 0);
        assert!(cmp(b"ab\0", b"abc\0", 5) < 0);
    }
}
