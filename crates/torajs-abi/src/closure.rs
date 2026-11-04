//! Field offsets of a closure cell ([`Tag::Closure`](crate::Tag::Closure)).
//!
//! ```text
//! +0   heap header
//! +8   fn_addr      entry point; the cell itself is its first argument
//! +16  drop_fn      releases the captures when the cell dies
//! +24  props        expando property bag, 0 until the first write
//! +32  boxed_entry  entry for calls through a dynamically typed value,
//!                   0 when the function cannot be called that way
//! +40  trace_fn     visits the captures for the cycle collector,
//!                   0 when no capture can sit on a cycle
//! +48  captures     8 bytes each
//! ```
//!
//! Every slot is 8 bytes. The props slot is at the same offset as in an
//! array cell and in an [`obj`](crate::obj) cell.

use crate::HEAP_HEADER_SIZE;

/// Entry point of the function: `fn(env, args...)`, where `env` is the
/// cell.
pub const FN_ADDR_OFF: usize = HEAP_HEADER_SIZE;

/// Function that releases the captures when the cell's refcount reaches
/// zero.
pub const DROP_FN_OFF: usize = HEAP_HEADER_SIZE + 8;

/// The function's expando property bag (a dynamic object), or 0 until a
/// property is first written to the function.
pub const PROPS_OFF: usize = HEAP_HEADER_SIZE + 16;

/// Entry taking `(env, argv, argc)` and returning a NaN-boxed value,
/// used when the function is called through a dynamically typed value;
/// 0 when the function cannot be called that way.
pub const BOXED_ENTRY_OFF: usize = HEAP_HEADER_SIZE + 24;

/// Function that visits the captured heap references for the cycle
/// collector; 0 when no capture can sit on a reference cycle.
pub const TRACE_FN_OFF: usize = HEAP_HEADER_SIZE + 32;

/// First captured value. Capture `i` is at `CAPTURES_OFF + 8 * i`.
pub const CAPTURES_OFF: usize = HEAP_HEADER_SIZE + 40;

const _: () = {
    assert!(FN_ADDR_OFF == 8);
    assert!(DROP_FN_OFF == 16);
    assert!(PROPS_OFF == 24);
    assert!(BOXED_ENTRY_OFF == 32);
    assert!(TRACE_FN_OFF == 40);
    assert!(CAPTURES_OFF == 48);
    assert!(PROPS_OFF == crate::arr::ARR_PROPS_OFF);
};
