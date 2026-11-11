//! How a String kernel reads its string operands.
//!
//! The kernels that take a string argument are generic over
//! [`ArgRead`]: the plain `extern "C"` entries instantiate them with
//! [`OwnedArg`], the owned-Str layout read they always did. The
//! torajs-str-view crate instantiates the same bodies with a reader
//! that also takes a substring view, so its `_v` twins are a separate
//! archive member that only a program calling one links.

use crate::lookup::str_view;

/// The read of a kernel's string operands.
pub trait ArgRead {
    /// The payload of an operand searched for, borrowed or rewritten.
    type Buf<'a>: AsRef<[u8]>;
    /// `(payload, code units, Latin-1)` of the operand searched for at
    /// `p`, read against a haystack whose encoding is `hay_latin1`.
    ///
    /// # Safety
    ///
    /// `p` must point at a live block of a layout the reader takes.
    unsafe fn read<'a>(hay_latin1: bool, p: *const u8) -> (Self::Buf<'a>, u32, bool);
    /// The haystack, or another operand that is searched in, not for.
    ///
    /// # Safety
    ///
    /// As [`ArgRead::read`].
    unsafe fn read_hay<'a>(p: *const u8) -> (&'a [u8], u32, bool);
}

/// [`ArgRead`] for the owned-Str layout.
pub enum OwnedArg {}

impl ArgRead for OwnedArg {
    type Buf<'a> = &'a [u8];
    #[inline(always)]
    unsafe fn read<'a>(_: bool, p: *const u8) -> (&'a [u8], u32, bool) {
        unsafe { str_view(p) }
    }
    #[inline(always)]
    unsafe fn read_hay<'a>(p: *const u8) -> (&'a [u8], u32, bool) {
        unsafe { str_view(p) }
    }
}
