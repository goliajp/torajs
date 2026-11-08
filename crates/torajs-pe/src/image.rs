//! The headers at the start of a PE32+ image, and the alignment
//! arithmetic that places sections after them.
//!
//! ```text
//!   file offset
//!     0x00   IMAGE_DOS_HEADER, e_lfanew = 0x80
//!     0x40   DOS_STUB
//!     0x80   "PE\0\0"
//!     0x84   IMAGE_FILE_HEADER
//!     0x98   IMAGE_OPTIONAL_HEADER64 (SizeOfOptionalHeader bytes)
//!      ..    IMAGE_SECTION_HEADER × NumberOfSections
//!      ..    zero to SizeOfHeaders, a multiple of FileAlignment
//! ```

use crate::dos::{DOS_STUB, DosHeader, PE_SIGNATURE};
use crate::file_header::CoffFileHeader;
use crate::le::put;
use crate::optional::OptionalHeader64;
use crate::section::SectionHeader;

/// `e_lfanew` of an image whose DOS header is followed by
/// [`DOS_STUB`]: the PE signature comes right after the stub.
pub const PE_HEADER_OFFSET: u32 = (DosHeader::SIZE + DOS_STUB.len()) as u32;

/// `x` rounded up to a multiple of `align`, a power of two; `None`
/// when `align` is not one or the result overflows.
pub const fn align_up(x: u32, align: u32) -> Option<u32> {
    if !align.is_power_of_two() {
        return None;
    }
    match x.checked_add(align - 1) {
        Some(v) => Some(v & !(align - 1)),
        None => None,
    }
}

/// The bytes from the start of the file to the end of the section
/// table, for an optional header of `optional_header_size` bytes and
/// `number_of_sections` sections: `SizeOfHeaders` before rounding up
/// to `FileAlignment`.
pub const fn headers_len(optional_header_size: usize, number_of_sections: usize) -> usize {
    PE_HEADER_OFFSET as usize
        + PE_SIGNATURE.len()
        + CoffFileHeader::SIZE
        + optional_header_size
        + number_of_sections * SectionHeader::SIZE
}

/// Write the DOS header, [`DOS_STUB`], the PE signature, `file`,
/// `optional` and the section table `sections` at the start of `out`,
/// returning the bytes written ([`headers_len`]). Bytes of `out` past
/// them are left as they are.
///
/// `None` when `out` is shorter than that, or `file` disagrees with
/// what follows it: `size_of_optional_header` is not
/// [`OptionalHeader64::size`], or `number_of_sections` is not the
/// length of `sections`.
pub fn write_headers(
    out: &mut [u8],
    file: &CoffFileHeader,
    optional: &OptionalHeader64,
    sections: &[SectionHeader],
) -> Option<usize> {
    let opt_size = optional.size();
    if usize::from(file.size_of_optional_header) != opt_size
        || usize::from(file.number_of_sections) != sections.len()
    {
        return None;
    }
    let len = headers_len(opt_size, sections.len());
    let o = out.get_mut(..len)?;
    put(o, 0, &DosHeader::new(PE_HEADER_OFFSET).to_bytes());
    put(o, DosHeader::SIZE, &DOS_STUB);
    let mut at = PE_HEADER_OFFSET as usize;
    put(o, at, &PE_SIGNATURE);
    at += PE_SIGNATURE.len();
    put(o, at, &file.to_bytes());
    at += CoffFileHeader::SIZE;
    put(o, at, &optional.to_bytes()[..opt_size]);
    at += opt_size;
    for s in sections {
        put(o, at, &s.to_bytes());
        at += SectionHeader::SIZE;
    }
    Some(len)
}

#[cfg(test)]
mod tests;
