//! The `_v` twins of the String kernels that take a string argument.
//!
//! A substring view (`Type::Substr`: an index, `charAt`, a split part, a
//! for-of char, a view's `slice`) shares `Tag::Str` with an owned Str
//! but not its layout, and the plain kernels read the owned layout
//! only. The compiler routes a call to a twin when an operand is
//! statically a view; a twin is the plain kernel's body instantiated
//! with [`ViewArg`], which reads each operand by its header flags.
//!
//! The twins are an archive member of their own, so a program that
//! routes no call here neither links nor walks them, and the plain
//! kernels never test a view flag.
//!
//! A view takes its parent's encoding, so a window of a UTF-16 string
//! can read as UTF-16 while it holds only Latin-1 units; an owned Str
//! is UTF-16 only when it holds a unit past 0xFF, and the kernels rely
//! on that. A twin narrows such a needle before it decides that a
//! Latin-1 haystack cannot hold it ([`view_needle`]), and narrows a
//! result built from such an operand ([`narrow_result`]).

#![no_std]

extern crate alloc;

#[cfg(test)]
extern crate std;

mod edit;
mod search;
#[cfg(test)]
mod tests;

use torajs_str::arg_read::ArgRead;
use torajs_str::eq::resolve_payload;
use torajs_str::lookup::PayloadBuf;

/// [`ArgRead`] for an owned Str or a substring view.
pub enum ViewArg {}

impl ArgRead for ViewArg {
    type Buf<'a> = PayloadBuf<'a>;
    #[inline(always)]
    unsafe fn read<'a>(hay_latin1: bool, p: *const u8) -> (PayloadBuf<'a>, u32, bool) {
        unsafe { view_needle(hay_latin1, p) }
    }
    #[inline(always)]
    unsafe fn read_hay<'a>(p: *const u8) -> (&'a [u8], u32, bool) {
        let (payload, latin1) = unsafe { resolve_payload(p) };
        (payload, code_units(payload, latin1), latin1)
    }
}

fn code_units(payload: &[u8], latin1: bool) -> u32 {
    (payload.len() >> usize::from(!latin1)) as u32
}

/// A needle read by its header flags and, against a Latin-1 haystack,
/// spelled in Latin-1 when it reads as UTF-16 but every code unit is
/// below 0x100.
///
/// # Safety
///
/// `p` must point at a valid owned-Str or Substr block.
pub unsafe fn view_needle<'a>(hay_latin1: bool, p: *const u8) -> (PayloadBuf<'a>, u32, bool) {
    let (needle, latin1) = unsafe { resolve_payload(p) };
    let len = code_units(needle, latin1);
    if hay_latin1 && !latin1 {
        let units = needle.as_chunks::<2>().0;
        if units.iter().all(|u| u[1] == 0) {
            let narrow = units.iter().map(|u| u[0]).collect();
            return (PayloadBuf::Owned(narrow), len, true);
        }
    }
    (PayloadBuf::Borrowed(needle), len, latin1)
}

/// `out`, a fresh owned Str, in its canonical encoding: a UTF-16 result
/// whose units all fit Latin-1 is copied to Latin-1 and released.
///
/// # Safety
///
/// `out` must be a fresh owned Str the caller owns.
pub unsafe fn narrow_result(out: *mut u8) -> *mut u8 {
    let (payload, latin1) = unsafe { resolve_payload(out) };
    if latin1 || payload.as_chunks::<2>().0.iter().any(|u| u[1] != 0) {
        return out;
    }
    let narrow = torajs_str::alloc_canonical::alloc_units_canonical(payload, false);
    unsafe { torajs_str::str_drop::__torajs_str_drop(out) };
    narrow
}
