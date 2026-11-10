//! `IMAGE_DOS_HEADER` — the 64-byte MS-DOS header an image starts
//! with — the conventional DOS stub, and the PE signature.
//!
//! ```text
//!   offset size name        note
//!     0     2  e_magic     "MZ"
//!     2    58  e_cblp ..   MS-DOS loader fields; the Windows loader
//!                          reads none of them
//!    60     4  e_lfanew    file offset of the PE signature
//! ```
//!
//! An image is the DOS header, an optional DOS program (the stub),
//! then at `e_lfanew` the four bytes `PE\0\0`, the COFF file header
//! and the optional header.

use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at};

/// `e_magic`: `MZ`.
pub const IMAGE_DOS_SIGNATURE: u16 = 0x5a4d;
/// The four bytes at `e_lfanew`.
pub const PE_SIGNATURE: [u8; 4] = *b"PE\0\0";

/// The 64-byte MS-DOS program that prints "This program cannot be run
/// in DOS mode." and exits, as Microsoft's and GNU's linkers emit it
/// right after the DOS header (so `e_lfanew` is `0x80`).
pub const DOS_STUB: [u8; 64] = *b"\x0e\x1f\xba\x0e\x00\xb4\x09\xcd\x21\xb8\x01\x4c\xcd\x21\
This program cannot be run in DOS mode.\r\r\n$\0\0\0\0\0\0\0";

/// `IMAGE_DOS_HEADER`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DosHeader {
    /// `e_magic`.
    pub magic: u16,
    /// `e_cblp`: bytes on the last 512-byte page of the DOS program.
    pub cblp: u16,
    /// `e_cp`: 512-byte pages in the DOS program.
    pub cp: u16,
    /// `e_crlc`: DOS relocations.
    pub crlc: u16,
    /// `e_cparhdr`: header size in 16-byte paragraphs.
    pub cparhdr: u16,
    /// `e_minalloc`.
    pub minalloc: u16,
    /// `e_maxalloc`.
    pub maxalloc: u16,
    /// `e_ss`.
    pub ss: u16,
    /// `e_sp`.
    pub sp: u16,
    /// `e_csum`.
    pub csum: u16,
    /// `e_ip`.
    pub ip: u16,
    /// `e_cs`.
    pub cs: u16,
    /// `e_lfarlc`: file offset of the DOS relocation table.
    pub lfarlc: u16,
    /// `e_ovno`.
    pub ovno: u16,
    /// `e_res`.
    pub res: [u16; 4],
    /// `e_oemid`.
    pub oemid: u16,
    /// `e_oeminfo`.
    pub oeminfo: u16,
    /// `e_res2`.
    pub res2: [u16; 10],
    /// `e_lfanew`.
    pub lfanew: u32,
}

impl DosHeader {
    /// On-disk size.
    pub const SIZE: usize = 64;

    /// The header Microsoft's linker writes in front of [`DOS_STUB`],
    /// pointing at a PE signature at `lfanew`.
    pub fn new(lfanew: u32) -> Self {
        Self {
            magic: IMAGE_DOS_SIGNATURE,
            cblp: 0x90,
            cp: 3,
            crlc: 0,
            cparhdr: 4,
            minalloc: 0,
            maxalloc: 0xffff,
            ss: 0,
            sp: 0xb8,
            csum: 0,
            ip: 0,
            cs: 0,
            lfarlc: 0x40,
            ovno: 0,
            res: [0; 4],
            oemid: 0,
            oeminfo: 0,
            res2: [0; 10],
            lfanew,
        }
    }

    /// Decode the header at the start of `b`, checking `e_magic`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        if u16_at(b, 0) != IMAGE_DOS_SIGNATURE {
            return Err(ParseError::BadDosMagic);
        }
        let f = |i: usize| u16_at(b, 2 * i);
        Ok(Self {
            magic: f(0),
            cblp: f(1),
            cp: f(2),
            crlc: f(3),
            cparhdr: f(4),
            minalloc: f(5),
            maxalloc: f(6),
            ss: f(7),
            sp: f(8),
            csum: f(9),
            ip: f(10),
            cs: f(11),
            lfarlc: f(12),
            ovno: f(13),
            res: core::array::from_fn(|i| f(14 + i)),
            oemid: f(18),
            oeminfo: f(19),
            res2: core::array::from_fn(|i| f(20 + i)),
            lfanew: u32_at(b, 60),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut w = [0u16; 30];
        w[..14].copy_from_slice(&[
            self.magic,
            self.cblp,
            self.cp,
            self.crlc,
            self.cparhdr,
            self.minalloc,
            self.maxalloc,
            self.ss,
            self.sp,
            self.csum,
            self.ip,
            self.cs,
            self.lfarlc,
            self.ovno,
        ]);
        w[14..18].copy_from_slice(&self.res);
        w[18] = self.oemid;
        w[19] = self.oeminfo;
        w[20..].copy_from_slice(&self.res2);
        let mut o = [0u8; Self::SIZE];
        for (i, v) in w.iter().enumerate() {
            put(&mut o, 2 * i, &v.to_le_bytes());
        }
        put(&mut o, 60, &self.lfanew.to_le_bytes());
        o
    }
}

/// The file offset of the COFF file header of the image `b`: checks
/// the DOS header and the PE signature it points at.
pub fn coff_header_offset(b: &[u8]) -> Result<usize, ParseError> {
    let at = DosHeader::parse(b)?.lfanew as usize;
    let end = at.saturating_add(PE_SIGNATURE.len());
    need(b, end)?;
    if b[at..end] != PE_SIGNATURE {
        return Err(ParseError::BadPeSignature);
    }
    Ok(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_finds_the_signature() {
        let h = DosHeader::new(0x80);
        let bytes = h.to_bytes();
        assert_eq!(DosHeader::parse(&bytes), Ok(h));
        assert_eq!(&bytes[..2], b"MZ");
        assert_eq!(&bytes[60..], &[0x80, 0, 0, 0]);

        let mut image = [0u8; 0x84];
        image[..64].copy_from_slice(&bytes);
        image[64..128].copy_from_slice(&DOS_STUB);
        assert_eq!(coff_header_offset(&image), Err(ParseError::BadPeSignature));
        image[0x80..].copy_from_slice(&PE_SIGNATURE);
        assert_eq!(coff_header_offset(&image), Ok(0x84));
        assert_eq!(
            coff_header_offset(&image[..0x82]),
            Err(ParseError::Truncated {
                need: 0x84,
                got: 0x82
            })
        );
    }

    #[test]
    fn rejects_a_missing_magic() {
        assert_eq!(DosHeader::parse(&[0; 64]), Err(ParseError::BadDosMagic));
        assert_eq!(
            DosHeader::parse(&[0; 63]),
            Err(ParseError::Truncated { need: 64, got: 63 })
        );
    }

    #[test]
    fn stub_is_the_conventional_program() {
        assert_eq!(
            DOS_STUB[..14],
            *b"\x0e\x1f\xba\x0e\x00\xb4\x09\xcd\x21\xb8\x01\x4c\xcd\x21"
        );
        assert_eq!(
            &DOS_STUB[14..53],
            b"This program cannot be run in DOS mode."
        );
        assert_eq!(&DOS_STUB[53..57], b"\r\r\n$");
    }
}
