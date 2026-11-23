//! Transfer table entries and how their holdings are let go of.

use core::ptr;

use crate::arena::Arena;
use crate::buf::layout;

pub(crate) const ENTRY: usize = 16;

pub(crate) const KIND_BYTES: u32 = 1;
pub(crate) const KIND_SHARED_BLOCK: u32 = 2;
pub(crate) const KIND_PORT: u32 = 3;
// kind 4 is reserved for a large byte store handed over by changing its
// owner instead of copying; nothing writes it yet, and reading it fails

/// Set in an entry's flags once its holding has been moved out.
pub(crate) const FLAG_TAKEN: u32 = 1 << 31;
/// Stored in a bytes block for a buffer that is not resizable.
pub(crate) const NO_MAX: u64 = u64::MAX;
/// A bytes block: byte length `u64`, maximum byte length `u64`, bytes.
pub(crate) const BYTES_HEADER: usize = 16;

/// What the caller does when a message lets go of a holding it cannot
/// free itself. Copied bytes the message frees on its own.
pub trait Release {
    /// Gives back the one count of a shared data block that the entry
    /// held.
    fn shared_block(&self, block: u64);
    /// Closes the end of a channel that the entry held.
    fn port(&self, channel: u64, end: u8);
}

/// One transfer table entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry<'m> {
    /// The contents of a transferred `ArrayBuffer`, copied into the
    /// arena. The receiver copies them out; the message frees them.
    Bytes {
        /// The contents.
        bytes: &'m [u8],
        /// The `maxByteLength` of a resizable buffer; `None` if fixed.
        max_byte_length: Option<u64>,
    },
    /// A shared data block, of which the message holds one count. The
    /// receiver takes its own count for each object it builds.
    SharedBlock(u64),
    /// One end of a transferred channel. The receiver takes it with
    /// [`Message::take_port`].
    Port {
        /// The channel state.
        channel: u64,
        /// Which end.
        end: u8,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct RawEntry {
    pub(crate) kind: u32,
    pub(crate) flags: u32,
    pub(crate) payload: u64,
}

impl RawEntry {
    pub(crate) fn to_bytes(self) -> [u8; ENTRY] {
        let mut b = [0u8; ENTRY];
        b[0..4].copy_from_slice(&self.kind.to_ne_bytes());
        b[4..8].copy_from_slice(&self.flags.to_ne_bytes());
        b[8..16].copy_from_slice(&self.payload.to_ne_bytes());
        b
    }

    /// # Safety
    ///
    /// `p` points at `ENTRY` readable bytes.
    pub(crate) unsafe fn read(p: *const u8) -> RawEntry {
        // SAFETY: the caller vouches for the bytes; entries sit at 8-byte
        // aligned offsets of an 8-byte aligned block.
        unsafe {
            RawEntry {
                kind: ptr::read(p as *const u32),
                flags: ptr::read(p.add(4) as *const u32),
                payload: ptr::read(p.add(8) as *const u64),
            }
        }
    }

    /// Lets go of the holding, unless it was taken.
    ///
    /// # Safety
    ///
    /// The entry was written by a [`MessageWriter`] over `arena` and has
    /// not been dropped before.
    pub(crate) unsafe fn drop_holding<A: Arena, R: Release + ?Sized>(self, arena: &A, release: &R) {
        if self.flags & FLAG_TAKEN != 0 {
            return;
        }
        match self.kind {
            KIND_BYTES if self.payload != 0 => {
                let p = self.payload as usize as *mut u8;
                // SAFETY: a filled bytes slot points at a live bytes block.
                let len = unsafe { ptr::read(p as *const u64) } as usize;
                // SAFETY: the block came from `arena` with this size.
                unsafe { arena.dealloc(p, layout(BYTES_HEADER + len)) };
            }
            KIND_SHARED_BLOCK => release.shared_block(self.payload),
            KIND_PORT => release.port(self.payload, self.flags as u8),
            _ => {}
        }
    }
}

pub(crate) fn round8(n: usize) -> usize {
    (n + 7) & !7
}
