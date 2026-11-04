//! The allocator's small size classes and the thread-local cache that
//! compiled code pops and pushes inline.
//!
//! The cache starts with one 16-byte row per small class, `{ head:
//! ptr, len: usize }`; a free block links to the next at
//! [`FREE_LINK_OFF`].

/// Small size classes: consecutive powers of two from 16.
pub const SIZE_CLASSES: [usize; 9] = [16, 32, 64, 128, 256, 512, 1024, 2048, 4096];

/// Number of small classes.
pub const N_CLASSES: usize = SIZE_CLASSES.len();

/// Largest small class.
pub const MAX_SMALL: usize = SIZE_CLASSES[N_CLASSES - 1];

/// The small class `size` rounds up to, or `None` past [`MAX_SMALL`]:
/// `ceil_log2(size) - 4`, clamped at zero.
#[inline]
pub const fn bucket_for(size: usize) -> Option<usize> {
    if size > MAX_SMALL {
        return None;
    }
    let ceil_log2 = usize::BITS - size.saturating_sub(1).leading_zeros();
    Some((ceil_log2 as usize).saturating_sub(4))
}

/// Row length at which a push spills to the shared lists. A power of
/// two, so the inline sequence tests one bit.
pub const SPILL_AT: usize = 256;

/// Offset in a free block of its free-list link. Past the first word,
/// so a freed block keeps the header word the program last wrote.
pub const FREE_LINK_OFF: usize = 8;

/// Offset of the rows in the cache.
pub const TLAB_ROWS_OFFSET: usize = 0;

/// Bytes per row.
pub const TLAB_ROW_STRIDE: usize = 16;

/// Offset of a row's `len`; its `head` is at 0.
pub const TLAB_ROW_LEN_OFF: usize = 8;

/// Word a freed block carries at [`FREE_LINK_OFF`] in a
/// use-after-free detecting build. That offset is an object cell's
/// class-tag slot and no class tag is this large, so a typed field read
/// can tell a dead cell from a live one.
pub const UAF_POISON: u64 = 0xdead_f4ee_dead_f4ee;

const _: () = assert!(SPILL_AT.is_power_of_two());
// every row is one ldp / stp signed offset from the cache
const _: () = assert!((N_CLASSES - 1) * TLAB_ROW_STRIDE <= 504);
