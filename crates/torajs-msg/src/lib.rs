//! Structured-clone messages for passing values between threads, for
//! `no_std` targets, with no dependencies.
//!
//! A value is serialized into a flat sequence of records that belongs to
//! no thread's heap, so the receiving thread can rebuild it in its own.
//! The crate never touches a global allocator: every block is allocated
//! and freed through an [`Arena`] the caller supplies, and may be freed
//! on a different thread from the one that allocated it.
//!
//! # Modules
//!
//! | item | contents |
//! |---|---|
//! | [`Arena`] | the allocation interface |
//! | [`record`] | the record format: [`Record`] and the types it carries |
//! | [`Writer`] | writes records into arena memory, growing by doubling |
//! | [`Reader`] | reads records back, checking every length and index |
//! | [`MessageWriter`], [`Message`] | a reference-counted message: records plus a transfer table of copied bytes, shared blocks and channel ends, let go of through [`Release`] |
//! | [`Inbox`] | a multi-producer single-consumer queue of messages, closed only by its consumer |
//!
//! # Example
//!
//! ```
//! use torajs_msg::{Arena, Reader, Record, Writer};
//! use torajs_msg::record::Str;
//!
//! struct System;
//! // SAFETY: forwards to the system allocator.
//! unsafe impl Arena for System {
//!     unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 {
//!         unsafe { std::alloc::alloc(l) }
//!     }
//!     unsafe fn dealloc(&self, p: *mut u8, l: core::alloc::Layout) {
//!         unsafe { std::alloc::dealloc(p, l) }
//!     }
//! }
//!
//! let mut w = Writer::new(&System).unwrap();
//! w.object_begin().unwrap();
//! w.string(Str::Latin1(b"n")).unwrap();
//! w.number(-0.0).unwrap();
//! w.end().unwrap();
//! let records = w.finish().unwrap();
//!
//! let mut r = Reader::new(records.as_bytes(), 0);
//! assert_eq!(r.next(), Ok(Some(Record::Object)));
//! assert_eq!(r.next(), Ok(Some(Record::String(Str::Latin1(b"n")))));
//! assert!(matches!(r.next(), Ok(Some(Record::Number(n))) if n.to_bits() == (-0.0f64).to_bits()));
//! assert_eq!(r.next(), Ok(Some(Record::End)));
//! assert_eq!(r.next(), Ok(None));
//! ```

#![no_std]

mod arena;
mod buf;
mod entry;
mod inbox;
mod message;
mod read;
pub mod record;
mod write;

pub use arena::{AllocError, Arena};
pub use entry::{Entry, Release};
pub use inbox::{Inbox, Undelivered, UndeliveredReason};
pub use message::{Message, MessageWriter};
pub use read::{ReadError, Reader};
pub use record::Record;
pub use write::{Records, WriteError, Writer};
