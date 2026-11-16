//! Layout of a capture box: the [`Tag::CaptureBox`](crate::Tag::CaptureBox)
//! cell a binding lives in once a closure captures it and something
//! writes it.
//!
//! ```text
//!   +0  universal heap header (refcount, tag, payload kind in flags)
//!   +8  the value word
//! ```
//!
//! Compiled code holds the address of the value word, so a read or a
//! write of the binding is one access at offset 0; the runtime and the
//! collector step back [`VALUE_OFF`] to the header. Each holder of the
//! pointer (the frame that declared the binding, every env that
//! captured it, a suspended async frame) owns one reference.
//!
//! The flags say what the value word holds: [`FLAG_CAPBOX_ANY`] a
//! NaN-boxed value, [`FLAG_CAPBOX_COPY`] a scalar (no edge), neither a
//! heap pointer or null. Both bits are CaptureBox-private reuses of
//! bits other tags use (the occupancy map in [`crate::flags`]); every
//! reader tests the tag first.

use crate::HEAP_HEADER_SIZE;

/// The value word holds a NaN-boxed `any` value: the collector and the
/// release decode it as one, so an immediate is no edge.
pub const FLAG_CAPBOX_ANY: u16 = 1 << 1;

/// The value word holds a plain scalar (a number, a boolean, a function
/// address, a borrowed element pointer): the box owns nothing through
/// it and stays out of the collector's graph. Set only where the boxing
/// site knows the payload is a Copy type, and on a box opened before
/// its binding's declaration ran, which settles the kind before it
/// stores the first value; a box that might hold a cell never has it.
pub const FLAG_CAPBOX_COPY: u16 = 1 << 3;

/// Bytes in a capture box.
pub const BOX_SIZE: usize = 16;

/// Alignment of a capture box.
pub const BOX_ALIGN: usize = 8;

/// Offset of the value word from the header; the pointer compiled code
/// holds is the box's address plus this.
pub const VALUE_OFF: usize = HEAP_HEADER_SIZE;

/// The flag bits that name the payload kind.
pub const KIND_MASK: u16 = FLAG_CAPBOX_ANY | FLAG_CAPBOX_COPY;

const _: () = assert!(VALUE_OFF + 8 == BOX_SIZE);
const _: () = assert!(FLAG_CAPBOX_ANY & FLAG_CAPBOX_COPY == 0);
