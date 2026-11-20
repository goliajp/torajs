//! Layout of a timer: a [`Tag::Timeout`](crate::Tag::Timeout) cell, what
//! `setTimeout` / `setInterval` answer, and what `setImmediate` answers
//! (flagged [`FLAG_IMMEDIATE`]).
//!
//! ```text
//! +0   heap header
//! +8   when, u64 (expiry, ms of the monotonic clock)
//! +16  seq, u64 (arming order)
//! +24  delay, u64 (ms; the repeat period of an interval)
//! +32  callback, AnyValue
//! +40  args: argc 1, the argument (AnyValue); argc >= 2, *u64
//! +48  argc, u32
//! +52  state, u16
//! +54  flags, u16 (FLAG_REFED, FLAG_REPEAT, FLAG_IMMEDIATE)
//! +56  slot, u32 (heap index while armed)
//! +60  id, u32 (the number `+timer` answers)
//! ```
//!
//! The substrate is torajs-timer; the any lane reads the id and the
//! flags to coerce and print a timer.

/// `id`, the timer's number (u32): what `+timer` answers and what
/// `clearTimeout(n)` looks a timer up by.
pub const ID_OFF: usize = 60;

/// `flags`, a u16 of [`FLAG_REFED`], [`FLAG_REPEAT`] and
/// [`FLAG_IMMEDIATE`].
pub const FLAGS_OFF: usize = 54;

/// Flag: the timer holds the process open while armed (`ref()`; set at
/// creation, cleared by `unref()`).
pub const FLAG_REFED: u16 = 1 << 0;

/// Flag: an interval (`setInterval`), printed as `Timeout (#N, repeats)`.
pub const FLAG_REPEAT: u16 = 1 << 1;

/// Flag: an immediate (`setImmediate`), printed as `Immediate (#N)`;
/// it waits in the immediate queue rather than the timer heap.
pub const FLAG_IMMEDIATE: u16 = 1 << 2;

/// Size of the whole cell.
pub const SIZE: usize = 64;
