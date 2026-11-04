//! The array cell. Fixed size: the slots live behind a data pointer,
//! so growing the array never moves the cell.
//!
//! ```text
//!  0  heap header
//!  8  len      u64
//! 16  cap      u32  of the current data buffer
//! 20  head     u32  physical slot of logical index 0 (deque shift)
//! 24  props    ptr  dynamic-property object, or null
//! 32  data     ptr  slots[cap]; cell + 40 until the first grow
//! 40  inline slots
//! ```
//!
//! Logical index `i` lives at `data + (head + i) * 8`.

use crate::HEAP_HEADER_SIZE;

/// Offset of the `len` u64.
pub const ARR_LEN_OFF: usize = HEAP_HEADER_SIZE;

/// Offset of the `cap` u32; the packed `cap, head` word starts here.
pub const ARR_CAP_OFF: usize = HEAP_HEADER_SIZE + 8;

/// Offset of the `head` u32.
pub const ARR_HEAD_OFF: usize = HEAP_HEADER_SIZE + 12;

/// Offset of the `props` pointer.
pub const ARR_PROPS_OFF: usize = HEAP_HEADER_SIZE + 16;

/// Offset of the `data` pointer.
pub const ARR_DATA_PTR_OFF: usize = HEAP_HEADER_SIZE + 24;

/// Size of the cell up to the inline slots; `data == cell +
/// ARR_CELL_SIZE` until the array first grows.
pub const ARR_CELL_SIZE: usize = HEAP_HEADER_SIZE + 32;
