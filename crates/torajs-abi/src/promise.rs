//! The promise cell (64 bytes): a 40-byte settled face and three
//! words of an inline reaction, so a `then` on a pending promise needs
//! no separate callback record.
//!
//! ```text
//!  0  heap header
//!  8  state u8 | value_is_heap u8 | has_handler u8 | value_repr u8
//! 12  deferred_state u8 | rx_kind u8 | rx_ret_repr u8 | rx_param_repr u8
//! 16  value       i64
//! 24  callbacks   tagged link (CB_INLINE_TAG / CB_FRAME_TAG in the low bits)
//! 32  props       dynamic-property object, or null
//! 40  rx_next     this cell's link in its source's callback list
//! 48  rx_source   the source promise, held until the reaction fires
//! 56  rx_cb       handler: a function pointer, or a closure with RX_CLOSURE
//! ```

use crate::Tag;

/// `type_tag` of a promise cell.
pub const TAG_PROMISE: u16 = Tag::Promise as u16;

/// Pending.
pub const STATE_PENDING: u8 = 0;
/// Fulfilled.
pub const STATE_FULFILLED: u8 = 1;
/// Rejected.
pub const STATE_REJECTED: u8 = 2;

/// Size of a promise cell.
pub const PROMISE_SIZE: usize = 64;

/// Offset of `state`.
pub const STATE_OFF: usize = 8;
/// Offset of `value_is_heap`.
pub const VALUE_IS_HEAP_OFF: usize = 9;
/// Offset of `has_handler` (`[[PromiseIsHandled]]`).
pub const HAS_HANDLER_OFF: usize = 10;
/// Offset of `value_repr`, one of the `REPR_*` codes.
pub const VALUE_REPR_OFF: usize = 11;
/// Offset of `deferred_state`.
pub const DEFERRED_STATE_OFF: usize = 12;
/// Offset of `rx_kind`, one of the `RX_*` codes.
pub const RX_KIND_OFF: usize = 13;
/// Offset of `rx_ret_repr`.
pub const RX_RET_REPR_OFF: usize = 14;
/// Offset of `rx_param_repr`.
pub const RX_PARAM_REPR_OFF: usize = 15;
/// Offset of `value`.
pub const VALUE_OFF: usize = 16;
/// Offset of `callbacks`.
pub const CALLBACKS_OFF: usize = 24;
/// Offset of `props`.
pub const PROPS_OFF: usize = 32;
/// Offset of `rx_next`.
pub const RX_NEXT_OFF: usize = 40;
/// Offset of `rx_source`.
pub const RX_SOURCE_OFF: usize = 48;
/// Offset of `rx_cb`.
pub const RX_CB_OFF: usize = 56;

/// Low bit of a callback-list link: the link names a derived promise
/// carrying an inline reaction.
pub const CB_INLINE_TAG: usize = 1;

/// Bit 1 of a callback-list link: the link names a parked async frame.
pub const CB_FRAME_TAG: usize = 2;

/// Both tag bits of a callback-list link.
pub const CB_TAGS: usize = CB_INLINE_TAG | CB_FRAME_TAG;

/// `rx_kind`: no unfired reaction. Bits 0-1 select the handler's
/// interest, bit 2 ([`RX_CLOSURE`]) says `rx_cb` is an owned closure,
/// bit 3 ([`RX_PARAM_ANY`]) says the handler's first parameter is `any`.
pub const RX_NONE: u8 = 0;
/// `.then(onFulfilled)`: fires on fulfilled, forwards rejected.
pub const RX_THEN: u8 = 1;
/// `.catch(onRejected)`: fires on rejected, forwards fulfilled.
pub const RX_CATCH: u8 = 2;
/// The interest bits of `rx_kind`.
pub const RX_INTEREST_MASK: u8 = 3;
/// `rx_cb` is a closure the cell owns.
pub const RX_CLOSURE: u8 = 4;
/// The handler's first parameter is `any`.
pub const RX_PARAM_ANY: u8 = 8;

/// `value_repr`: never stamped.
pub const REPR_UNSTAMPED: u8 = 0;
/// Raw integer bits.
pub const REPR_I64: u8 = 1;
/// `f64` bits.
pub const REPR_F64: u8 = 2;
/// 0 / 1.
pub const REPR_BOOL: u8 = 3;
/// A string slot: null, the undefined sentinel, or a `Str` cell.
pub const REPR_STR: u8 = 4;
/// A refcounted cell pointer.
pub const REPR_HEAP: u8 = 5;
/// Already a NaN-boxed value.
pub const REPR_ANY: u8 = 6;
/// `void`: the slot holds a 0 filler and reads as `undefined`.
pub const REPR_VOID: u8 = 7;
/// `null` (the slot holds 0).
pub const REPR_NULL: u8 = 8;
/// A handler's parameter lane only, never a stamp: a heap-class slot
/// whose argument nothing proved, so the handler's boxed adapter tests
/// the settled value against the slot before the typed body takes it.
pub const REPR_SHAPED: u8 = 9;

/// Bit 8 of the `then` / `catch` kernels' repr word: the handler's
/// first parameter is `any`. The low byte is the return repr.
pub const PARAM_ANY_FLAG: i64 = 256;

/// Shift of the handler's first-parameter repr (bits 16-23) in the
/// same word; zero when that parameter is `any`.
pub const PARAM_REPR_SHIFT: i64 = 16;
