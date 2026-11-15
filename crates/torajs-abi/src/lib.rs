//! Heap object layout shared by the torajs compiler and runtime.
//!
//! Compiled code reads and writes heap cells at fixed offsets, and the
//! runtime defines the same cells as Rust structs. This crate is the
//! one place those numbers are written down: the 8-byte [`HeapHeader`]
//! every refcounted object starts with, its [`Tag`] and flag bits, the
//! NaN-boxed value encoding ([`nanbox`]), the field offsets of the cell
//! types compiled code touches inline ([`str`](mod@str), [`arr`], [`dynobj`],
//! [`promise`], [`closure`], [`obj`], [`wrapper`]) and the allocator's small size classes and thread-local
//! cache rows ([`tlab`]), and the `f64` bits an unboxed `number` slot
//! holds for `undefined` ([`F64_UNDEF_SENTINEL_BITS`]).
//!
//! Constants, `const fn`s and plain data only: `no_std` without
//! `alloc`, no dependencies, no `unsafe`. A runtime crate that defines
//! a cell as a struct checks its field offsets against these constants
//! at compile time.

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs, missing_debug_implementations)]

pub mod arr;
pub mod arr_kind;
pub mod capture_box;
pub mod closure;
pub mod color;
pub mod dynobj;
pub mod error;
pub mod flags;
mod header;
pub mod nanbox;
pub mod obj;
pub mod promise;
pub mod response;
pub mod str;
pub mod tag;
pub mod timeout;
pub mod tlab;
mod undef_f64;
pub mod wrapper;

pub use arr_kind::{
    ARR_ELEM_KIND_MASK, ARR_ELEM_KIND_SHIFT, ARR_KIND_BOOL, ARR_KIND_F64, ARR_KIND_HEAP,
    ARR_KIND_I64, ARR_KIND_INLINE, ARR_KIND_UNSET, SLOT_KIND_NONE, SLOT_LEVEL_BITS, SLOT_TAG_NONE,
};
pub use capture_box::{FLAG_CAPBOX_ANY, FLAG_CAPBOX_COPY};
pub use color::{COLOR_MASK, COLOR_SHIFT, Color};
pub use flags::*;
pub use header::{
    ANY_ACCESSOR_TAG, AnySlotTag, HEADER_FLAGS_OFF, HEADER_TAG_OFF, HEAP_HEADER_SIZE, HeapHeader,
};
pub use tag::Tag;
pub use undef_f64::F64_UNDEF_SENTINEL_BITS;

#[cfg(test)]
mod tests;
