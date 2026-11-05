//! The kernel CSPRNG at the ABI, for the runtime crates that do not
//! link the syscall layer themselves (`crypto.getRandomValues` /
//! `crypto.randomUUID` live in torajs-buffer). The same source
//! `Math.random` seeds from, one call per 256 bytes because that is
//! the most one `getentropy(2)` call returns.

/// The most bytes one `getentropy(2)` call fills.
const CHUNK: usize = 256;

/// Fill `buf` from the kernel CSPRNG, `CHUNK` bytes per call.
/// `Err` carries the failing call's errno.
pub fn fill(buf: &mut [u8]) -> Result<(), torajs_syscall::Errno> {
    for chunk in buf.chunks_mut(CHUNK) {
        // SAFETY: `chunk` is a live, writable slice of its own length
        unsafe { torajs_syscall::getentropy(chunk) }?;
    }
    Ok(())
}

/// `fill` at the ABI: 0, or -1 when the kernel refused.
///
/// # Safety
/// `ptr` points to `len` writable bytes (or `len` is 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_entropy_fill(ptr: *mut u8, len: u64) -> i64 {
    if len == 0 {
        return 0;
    }
    let buf = unsafe { core::slice::from_raw_parts_mut(ptr, len as usize) };
    if fill(buf).is_ok() { 0 } else { -1 }
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn fills_more_than_one_chunk() {
        let mut a = [0u8; 600];
        let mut b = [0u8; 600];
        fill(&mut a).expect("fill a");
        fill(&mut b).expect("fill b");
        // each 256-byte call wrote its part: no chunk left all zero
        for (ca, cb) in a.chunks(256).zip(b.chunks(256)) {
            assert_ne!(ca, &[0u8; 256][..ca.len()]);
            assert_ne!(ca, cb);
        }
    }

    #[test]
    fn empty_is_a_no_op() {
        fill(&mut []).expect("empty fill");
    }
}
