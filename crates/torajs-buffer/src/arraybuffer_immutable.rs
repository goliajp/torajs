//! Immutable ArrayBuffers (immutable-arraybuffer proposal). The
//! `[[ArrayBufferIsImmutable]]` slot is header bit `FLAG_AB_IMMUTABLE`:
//! set once, when the cell is minted here, and never cleared. Both
//! mints take their cell from [`allocate`], so the allocation entry
//! stays the one writer of `Tag::ArrayBuffer`.

use core::ffi::{c_char, c_void};

use torajs_anyvalue::__torajs_anyv_box_pointer;
use torajs_anyvalue::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr};
use torajs_rc::FLAG_AB_IMMUTABLE;

use crate::arraybuffer::{
    BYTE_LEN_OFF, DATA_OFF, NOT_RESIZABLE, allocate, byte_len, data_ptr, is_arraybuffer,
};

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_throw_range_error(msg: *const u8);
}

/// §25.1.3.4 IsImmutableBuffer — the header bit, which never changes
/// once set.
///
/// # Safety
/// `ptr` is a live ArrayBuffer cell.
#[inline]
pub(crate) unsafe fn is_immutable(ptr: *mut c_void) -> bool {
    unsafe { ptr.cast::<u8>().add(6).cast::<u16>().read() & FLAG_AB_IMMUTABLE != 0 }
}

/// # Safety
/// `cell` is a live ArrayBuffer cell no view has seen yet.
unsafe fn mark_immutable(cell: *mut c_void) {
    unsafe {
        let flags = cell.cast::<u8>().add(6).cast::<u16>();
        flags.write(flags.read() | FLAG_AB_IMMUTABLE);
    }
}

/// §25.1.3.2 AllocateImmutableArrayBuffer: a fixed-length buffer of
/// `len` bytes whose first `count` come from `from`, marked immutable.
/// The copy below is the only store that ever reaches its bytes.
///
/// Null when the reservation fails, as for [`allocate`].
///
/// # Safety
/// `from` addresses at least `count` readable bytes; `count <= len`.
pub(crate) unsafe fn allocate_immutable(len: i64, from: *const u8, count: i64) -> *mut c_void {
    let cell = allocate(len, NOT_RESIZABLE);
    if cell.is_null() {
        return cell;
    }
    unsafe {
        if count > 0 {
            core::ptr::copy_nonoverlapping(from, data_ptr(cell), count as usize);
        }
        mark_immutable(cell);
    }
    cell
}

/// `transferToImmutable` over a fixed-length buffer that keeps its
/// length: a fresh immutable cell takes over `ptr`'s byte store as it
/// is, and `ptr` is left detached. No byte is copied; the fresh cell's
/// own one-byte placeholder store is given back. The reservation of a
/// fixed-length buffer is exactly its length (one byte when empty), so
/// the new cell gives back the same figure the old one would have.
///
/// Null (and `ptr` untouched) when the cell cannot be allocated.
///
/// # Safety
/// `ptr` is a live, attached, fixed-length ArrayBuffer cell.
pub(crate) unsafe fn move_to_immutable(ptr: *mut c_void) -> *mut c_void {
    let cell = allocate(0, NOT_RESIZABLE);
    if cell.is_null() {
        return cell;
    }
    unsafe {
        let placeholder = core::alloc::Layout::from_size_align(1, 8).unwrap();
        std::alloc::dealloc(data_ptr(cell), placeholder);
        *(cell.cast::<u8>().add(DATA_OFF) as *mut *mut u8) = data_ptr(ptr);
        *(cell.cast::<u8>().add(BYTE_LEN_OFF) as *mut i64) = byte_len(ptr);
        mark_immutable(cell);
        *(ptr.cast::<u8>().add(DATA_OFF) as *mut *mut u8) = core::ptr::null_mut();
        *(ptr.cast::<u8>().add(BYTE_LEN_OFF) as *mut i64) = 0;
    }
    cell
}

/// An immutable ArrayBuffer over `len` bytes of the program image at
/// `data`, which it borrows: no byte is copied and none is ever
/// written (the immutable bit refuses every store). The cell is born
/// holding two references, one for the caller and one the image keeps
/// and never gives back, so neither a drop to zero nor the cycle
/// collector (which only counts references from other cells) ever
/// reaches the dealloc of `data`. Null `data` is a TypeError: the
/// compiler passes null only when the argument was not a string
/// literal.
///
/// # Safety
/// `data` is null, or addresses `len` bytes that stay mapped and
/// unwritten for the life of the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arraybuffer_static_immutable(
    data: *const u8,
    len: i64,
) -> AnyValue {
    if data.is_null() {
        unsafe {
            __torajs_throw_type_error(c"ArrayBuffer over program bytes: not a literal".as_ptr())
        };
        return VALUE_UNDEFINED;
    }
    let cell = allocate(0, NOT_RESIZABLE);
    if cell.is_null() {
        unsafe {
            __torajs_throw_range_error(
                c"ArrayBuffer over program bytes: allocation failed"
                    .as_ptr()
                    .cast(),
            )
        };
        return VALUE_UNDEFINED;
    }
    unsafe {
        let placeholder = core::alloc::Layout::from_size_align(1, 8).unwrap();
        std::alloc::dealloc(data_ptr(cell), placeholder);
        *(cell.cast::<u8>().add(DATA_OFF) as *mut *const u8) = data;
        *(cell.cast::<u8>().add(BYTE_LEN_OFF) as *mut i64) = len;
        mark_immutable(cell);
        torajs_rc::__torajs_rc_inc(cell);
        __torajs_anyv_box_pointer(cell)
    }
}

/// `get ArrayBuffer.prototype.immutable` (immutable-arraybuffer
/// proposal §25.1.6.1).
///
/// # Safety
/// `av` is a live AnyValue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arraybuffer_immutable(av: AnyValue) -> i64 {
    if !is_arraybuffer(av) {
        unsafe {
            __torajs_throw_type_error(
                c"ArrayBuffer.prototype.immutable called on incompatible receiver".as_ptr(),
            )
        };
        return 0;
    }
    i64::from(unsafe { is_immutable(as_void_ptr(av)) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arraybuffer::{CELL_SIZE, max_byte_len};

    /// Gives back a fixed-length cell and its store.
    unsafe fn free(cell: *mut c_void) {
        unsafe {
            let data = data_ptr(cell);
            if !data.is_null() {
                let n = byte_len(cell).max(1) as usize;
                std::alloc::dealloc(data, core::alloc::Layout::from_size_align(n, 8).unwrap());
            }
            let layout = core::alloc::Layout::from_size_align(CELL_SIZE, 8).unwrap();
            std::alloc::dealloc(cell.cast::<u8>(), layout);
        }
    }

    #[test]
    fn an_immutable_allocation_copies_its_prefix_and_zero_fills() {
        unsafe {
            let src = [7u8, 8, 9];
            let cell = allocate_immutable(5, src.as_ptr(), 2);
            assert!(is_immutable(cell));
            assert_eq!(byte_len(cell), 5);
            assert_eq!(max_byte_len(cell), NOT_RESIZABLE);
            let bytes = core::slice::from_raw_parts(data_ptr(cell), 5);
            assert_eq!(bytes, &[7, 8, 0, 0, 0]);
            free(cell);
        }
    }

    static THROWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    // the throw state lives in another runtime crate, linked only into
    // programs; the test binary counts the calls instead
    #[unsafe(no_mangle)]
    extern "C" fn __torajs_throw_type_error(_msg: *const c_char) {
        THROWN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    #[unsafe(no_mangle)]
    extern "C" fn __torajs_throw_range_error(_msg: *const u8) {
        THROWN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    // the refcount release links against the weak-reference hook
    #[unsafe(no_mangle)]
    extern "C" fn __torajs_weakref_target_dying(_target: *mut c_void) {}

    #[test]
    fn a_static_buffer_borrows_the_bytes_and_keeps_a_reference() {
        static BYTES: [u8; 5] = [0, 0xff, 0x80, b'\n', b'A'];
        unsafe {
            for len in [5i64, 0] {
                let av = __torajs_arraybuffer_static_immutable(BYTES.as_ptr(), len);
                let cell = as_void_ptr(av);
                assert!(is_arraybuffer(av));
                assert!(is_immutable(cell));
                assert_eq!(data_ptr(cell).cast_const(), BYTES.as_ptr());
                assert_eq!(byte_len(cell), len);
                assert_eq!(cell.cast::<u32>().read(), 2);
                // the caller's reference goes; the image's stays
                assert_eq!(torajs_rc::__torajs_rc_dec(cell), 0);
                assert_eq!(cell.cast::<u32>().read(), 1);
                assert_eq!(data_ptr(cell).cast_const(), BYTES.as_ptr());
                assert_eq!(BYTES, [0, 0xff, 0x80, b'\n', b'A']);
                let layout = core::alloc::Layout::from_size_align(CELL_SIZE, 8).unwrap();
                std::alloc::dealloc(cell.cast::<u8>(), layout);
            }
        }
    }

    #[test]
    fn a_static_buffer_over_null_is_a_type_error() {
        let before = THROWN.load(std::sync::atomic::Ordering::SeqCst);
        let av = unsafe { __torajs_arraybuffer_static_immutable(core::ptr::null(), 3) };
        assert_eq!(av, VALUE_UNDEFINED);
        assert_eq!(THROWN.load(std::sync::atomic::Ordering::SeqCst), before + 1);
    }

    #[test]
    fn a_move_hands_the_store_over_and_detaches_the_source() {
        unsafe {
            for len in [0i64, 4] {
                let src = allocate(len, NOT_RESIZABLE);
                assert!(!is_immutable(src));
                let store = data_ptr(src);
                let moved = move_to_immutable(src);
                assert!(is_immutable(moved));
                assert_eq!(data_ptr(moved), store);
                assert_eq!(byte_len(moved), len);
                assert_eq!(max_byte_len(moved), NOT_RESIZABLE);
                assert!(data_ptr(src).is_null());
                assert_eq!(byte_len(src), 0);
                free(moved);
                free(src);
            }
        }
    }
}
