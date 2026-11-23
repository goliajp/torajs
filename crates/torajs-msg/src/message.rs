//! Reference-counted messages: records plus a transfer table in one
//! arena block.
//!
//! Layout of the block, all fields native-endian:
//!
//! | offset | field |
//! |---|---|
//! | 0 | reference count, `u32`, atomic |
//! | 4 | record byte count, `u32` |
//! | 8 | transfer entry count, `u32` |
//! | 16 | the records |
//! | record end rounded up to 8 | the entries, 16 bytes each: kind `u32`, flags `u32`, payload `u64` |
//!
//! The header has no queue link; a message is queued through separately
//! allocated nodes, so one message can sit in several inboxes at once.

use core::fmt;
use core::ptr::{self, NonNull};
use core::sync::atomic::{AtomicU32, Ordering, fence};

use crate::arena::Arena;
use crate::buf::{Buf, layout};
use crate::entry::{
    BYTES_HEADER, ENTRY, Entry, FLAG_TAKEN, KIND_BYTES, KIND_PORT, KIND_SHARED_BLOCK, NO_MAX,
    RawEntry, Release, round8,
};
use crate::read::{ReadError, Reader};
use crate::write::{WriteError, Writer};

const HEADER: usize = 16;

/// Builds a [`Message`]: records through [`MessageWriter::records`],
/// transfer entries through the `push_*` methods.
///
/// Dropping an unfinished writer lets go of every entry pushed so far,
/// through `release` for shared blocks and ports, so a failed
/// serialization leaks nothing.
pub struct MessageWriter<'a, A: Arena, R: Release + ?Sized> {
    records: Writer<'a, A>,
    entries: Option<Buf<'a, A>>,
    release: &'a R,
}

impl<A: Arena, R: Release + ?Sized> fmt::Debug for MessageWriter<'_, A, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MessageWriter")
            .field("records", &self.records)
            .field("entries", &self.entry_count())
            .finish_non_exhaustive()
    }
}

impl<'a, A: Arena, R: Release + ?Sized> MessageWriter<'a, A, R> {
    /// Starts a message.
    pub fn new(arena: &'a A, release: &'a R) -> Result<Self, WriteError> {
        let mut records = Writer::with_base(arena, HEADER)?;
        records.entries = Some(0);
        Ok(MessageWriter {
            records,
            entries: None,
            release,
        })
    }

    /// The writer for the records. Its [`Writer::transfer`] accepts the
    /// indices of the entries pushed so far.
    pub fn records(&mut self) -> &mut Writer<'a, A> {
        &mut self.records
    }

    /// The number of entries pushed so far.
    pub fn entry_count(&self) -> u32 {
        self.entries
            .as_ref()
            .map_or(0, |b| (b.len() / ENTRY) as u32)
    }

    fn entry_ptr(&self, index: u32) -> Option<*mut u8> {
        let buf = self.entries.as_ref()?;
        let at = (index as usize).checked_mul(ENTRY)?;
        (at < buf.len()).then(|| buf.as_slice()[at..].as_ptr() as *mut u8)
    }

    fn push(&mut self, e: RawEntry) -> Result<u32, WriteError> {
        let n = self.entry_count();
        if n == u32::MAX {
            return Err(WriteError::TooLarge);
        }
        let buf = match &mut self.entries {
            Some(b) => b,
            None => self
                .entries
                .insert(Buf::new(self.records.buf.arena(), 4 * ENTRY)?),
        };
        buf.push(&e.to_bytes())?;
        self.records.entries = Some(n + 1);
        Ok(n)
    }

    /// Pushes a shared data block. The entry owns one count of the block,
    /// which the caller took beforehand; on success or failure alike the
    /// count is the message's to give back.
    pub fn push_shared_block(&mut self, block: u64) -> Result<u32, WriteError> {
        let e = RawEntry {
            kind: KIND_SHARED_BLOCK,
            flags: 0,
            payload: block,
        };
        self.push(e)
            .inspect_err(|_| self.release.shared_block(block))
    }

    /// Pushes one end of a channel, which the entry then owns; on failure
    /// it is closed at once.
    pub fn push_port(&mut self, channel: u64, end: u8) -> Result<u32, WriteError> {
        let e = RawEntry {
            kind: KIND_PORT,
            flags: end as u32,
            payload: channel,
        };
        self.push(e)
            .inspect_err(|_| self.release.port(channel, end))
    }

    /// Reserves an entry for a transferred `ArrayBuffer`, whose bytes are
    /// filled in with [`MessageWriter::fill_bytes`] once the whole value
    /// has been written; the source is detached only after that.
    pub fn push_bytes_slot(&mut self) -> Result<u32, WriteError> {
        self.push(RawEntry {
            kind: KIND_BYTES,
            flags: 0,
            payload: 0,
        })
    }

    /// Copies a transferred buffer's bytes into the slot `index`.
    pub fn fill_bytes(
        &mut self,
        index: u32,
        bytes: &[u8],
        max_byte_length: Option<u64>,
    ) -> Result<(), WriteError> {
        let p = self.entry_ptr(index).ok_or(WriteError::BadTransfer)?;
        // SAFETY: `entry_ptr` points at a whole entry.
        let mut e = unsafe { RawEntry::read(p) };
        if e.kind != KIND_BYTES || e.payload != 0 {
            return Err(WriteError::BadTransfer);
        }
        if max_byte_length.is_some_and(|m| m < bytes.len() as u64) {
            return Err(WriteError::MaxBelowLength);
        }
        let size = BYTES_HEADER
            .checked_add(bytes.len())
            .ok_or(WriteError::TooLarge)?;
        let arena = self.records.buf.arena();
        // SAFETY: `size` is at least the non-zero header size.
        let block = unsafe { arena.alloc(layout(size)) };
        if block.is_null() {
            return Err(WriteError::Alloc);
        }
        // SAFETY: the block holds the header and `bytes.len()` bytes.
        unsafe {
            ptr::write(block as *mut u64, bytes.len() as u64);
            ptr::write(block.add(8) as *mut u64, max_byte_length.unwrap_or(NO_MAX));
            ptr::copy_nonoverlapping(bytes.as_ptr(), block.add(BYTES_HEADER), bytes.len());
        }
        e.payload = block as usize as u64;
        let at = index as usize * ENTRY;
        if let Some(buf) = &mut self.entries {
            buf.patch(at, &e.to_bytes());
        }
        Ok(())
    }

    /// Finishes the message with a reference count of one. Fails if a
    /// bytes slot was never filled.
    pub fn finish(mut self) -> Result<Message, WriteError> {
        let n = self.entry_count();
        let entry_bytes = n as usize * ENTRY;
        for i in 0..n {
            let p = self.entry_ptr(i).ok_or(WriteError::BadTransfer)?;
            // SAFETY: `entry_ptr` points at a whole entry.
            let e = unsafe { RawEntry::read(p) };
            if e.kind == KIND_BYTES && e.payload == 0 {
                return Err(WriteError::BadTransfer);
            }
        }
        let record_len = self.records.len() as u32;
        let entries_at = round8(self.records.buf.len());
        // the one fallible step: while it can fail the entries are still
        // the writer's, and its drop gives them back
        self.records.buf.resize(entries_at + entry_bytes)?;
        let pad = entries_at - self.records.buf.len();
        let mut hdr = [0u8; HEADER];
        hdr[0..4].copy_from_slice(&1u32.to_ne_bytes());
        hdr[4..8].copy_from_slice(&record_len.to_ne_bytes());
        hdr[8..12].copy_from_slice(&n.to_ne_bytes());
        let this = core::mem::ManuallyDrop::new(self);
        // SAFETY: `this` is never used or dropped again, and each field
        // is moved out exactly once.
        let (mut buf, entries) =
            unsafe { (ptr::read(&this.records.buf), ptr::read(&this.entries)) };
        buf.fill_reserved(pad, entries.as_ref().map_or(&[], |e| e.as_slice()));
        buf.patch(0, &hdr);
        drop(entries);
        Ok(Message {
            hdr: buf.into_raw().cast(),
        })
    }
}

impl<A: Arena, R: Release + ?Sized> Drop for MessageWriter<'_, A, R> {
    fn drop(&mut self) {
        let arena = self.records.buf.arena();
        for i in 0..self.entry_count() {
            if let Some(p) = self.entry_ptr(i) {
                // SAFETY: each entry was pushed by this writer and is
                // dropped once, here.
                unsafe { RawEntry::read(p).drop_holding(arena, self.release) };
            }
        }
    }
}

#[repr(C)]
struct Header {
    refs: AtomicU32,
    record_len: u32,
    entry_count: u32,
    _pad: u32,
}

/// A finished message: one counted reference to an immutable block of
/// records and transfer entries.
///
/// A handle does not free anything when dropped, since freeing needs the
/// arena and the [`Release`] actions; give every handle back with
/// [`Message::release`], or pass it on through [`Message::into_raw`].
pub struct Message {
    hdr: NonNull<Header>,
}

// SAFETY: after `finish` the block is only read, except for the atomic
// count and the taken flag, which `take_port` writes under the contract
// that its caller holds the only reference.
unsafe impl Send for Message {}
// SAFETY: as above.
unsafe impl Sync for Message {}

impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Message")
            .field("records", &self.records().len())
            .field("entries", &self.entry_count())
            .finish()
    }
}

impl Message {
    fn header(&self) -> &Header {
        // SAFETY: a handle keeps the block alive.
        unsafe { self.hdr.as_ref() }
    }

    fn base(&self) -> *mut u8 {
        self.hdr.as_ptr() as *mut u8
    }

    fn entries_offset(&self) -> usize {
        round8(HEADER + self.header().record_len as usize)
    }

    fn block_size(&self) -> usize {
        self.entries_offset() + self.header().entry_count as usize * ENTRY
    }

    /// The record bytes.
    pub fn records(&self) -> &[u8] {
        let len = self.header().record_len as usize;
        // SAFETY: the records follow the header inside the block.
        unsafe { core::slice::from_raw_parts(self.base().add(HEADER), len) }
    }

    /// A reader over the records, accepting transfer references to this
    /// message's entries.
    pub fn reader(&self) -> Reader<'_> {
        Reader::new(self.records(), self.entry_count())
    }

    /// The number of transfer entries.
    pub fn entry_count(&self) -> u32 {
        self.header().entry_count
    }

    fn raw_entry(&self, index: u32) -> Result<(*mut u8, RawEntry), ReadError> {
        if index >= self.entry_count() {
            return Err(ReadError::BadEntry { index });
        }
        // SAFETY: the entry lies inside the block.
        let p = unsafe {
            self.base()
                .add(self.entries_offset() + index as usize * ENTRY)
        };
        // SAFETY: as above.
        Ok((p, unsafe { RawEntry::read(p) }))
    }

    /// The entry `index`. A port that has been taken reads as
    /// [`ReadError::BadEntry`].
    pub fn entry(&self, index: u32) -> Result<Entry<'_>, ReadError> {
        let (_, e) = self.raw_entry(index)?;
        if e.flags & FLAG_TAKEN != 0 {
            return Err(ReadError::BadEntry { index });
        }
        Ok(match e.kind {
            KIND_BYTES => {
                let p = e.payload as usize as *const u8;
                // SAFETY: `finish` saw every bytes slot filled, so the
                // payload points at a live bytes block.
                let (len, max) = unsafe {
                    (
                        ptr::read(p as *const u64),
                        ptr::read(p.add(8) as *const u64),
                    )
                };
                Entry::Bytes {
                    // SAFETY: the block holds `len` bytes after its header.
                    bytes: unsafe {
                        core::slice::from_raw_parts(p.add(BYTES_HEADER), len as usize)
                    },
                    max_byte_length: (max != NO_MAX).then_some(max),
                }
            }
            KIND_SHARED_BLOCK => Entry::SharedBlock(e.payload),
            KIND_PORT => Entry::Port {
                channel: e.payload,
                end: e.flags as u8,
            },
            _ => return Err(ReadError::BadEntry { index }),
        })
    }

    /// Moves the channel end out of port entry `index`; the message will
    /// no longer close it.
    ///
    /// # Safety
    ///
    /// The caller holds the only reference to the message.
    pub unsafe fn take_port(&self, index: u32) -> Result<(u64, u8), ReadError> {
        let (p, mut e) = self.raw_entry(index)?;
        if e.kind != KIND_PORT || e.flags & FLAG_TAKEN != 0 {
            return Err(ReadError::BadEntry { index });
        }
        e.flags |= FLAG_TAKEN;
        // SAFETY: the sole holder may write its entries.
        unsafe { ptr::write(p.add(4) as *mut u32, e.flags) };
        Ok((e.payload, e.flags as u8))
    }

    /// Takes another reference.
    pub fn retain(&self) -> Message {
        // Relaxed: the new reference comes from one that keeps the block
        // alive, so nothing needs ordering against it.
        self.header().refs.fetch_add(1, Ordering::Relaxed);
        Message { hdr: self.hdr }
    }

    /// Gives back this reference. The last one frees the block and lets
    /// go of every entry not taken: copied bytes are freed, shared blocks
    /// and ports go to `release`. Dropping a message nobody read is the
    /// same call.
    ///
    /// # Safety
    ///
    /// `arena` is the arena the message was written with.
    pub unsafe fn release<A: Arena, R: Release + ?Sized>(self, arena: &A, release: &R) {
        // Release: this holder's reads and writes of the block happen
        // before whoever frees it.
        if self.header().refs.fetch_sub(1, Ordering::Release) != 1 {
            return;
        }
        // Acquire: pairs with every other holder's release above.
        fence(Ordering::Acquire);
        for i in 0..self.entry_count() {
            if let Ok((_, e)) = self.raw_entry(i) {
                // SAFETY: the entries were written over `arena` and this is
                // the one place a finished message drops them.
                unsafe { e.drop_holding(arena, release) };
            }
        }
        // SAFETY: the block came from `arena` with exactly this size.
        unsafe { arena.dealloc(self.base(), layout(self.block_size())) };
    }

    /// Gives up the handle without touching the count.
    pub fn into_raw(self) -> *mut u8 {
        self.base()
    }

    /// Takes back a handle given up by [`Message::into_raw`].
    ///
    /// # Safety
    ///
    /// `p` came from `into_raw`, and that reference has not been taken
    /// back before.
    pub unsafe fn from_raw(p: *mut u8) -> Message {
        Message {
            // SAFETY: `into_raw` never returns null.
            hdr: unsafe { NonNull::new_unchecked(p as *mut Header) },
        }
    }
}
