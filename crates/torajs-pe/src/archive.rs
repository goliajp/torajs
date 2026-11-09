//! The COFF archive (`.lib`) format: the signature, the 60-byte member
//! header, the member names, and a walk over the members.
//!
//! ```text
//!   "!<arch>\n"
//!   member: 60-byte header, data, a '\n' pad byte when the data's
//!           size is odd
//!   header  offset size  name   note (ASCII, space-padded)
//!             0     16   Name   "name/", "/", "//", "/<offset>"
//!            16     12   Date   seconds since 1970, decimal
//!            28      6   UserID
//!            34      6   GroupID
//!            40      8   Mode   octal
//!            48     10   Size   the data's size, decimal
//!            58      2   End    "`\n"
//! ```
//!
//! The first two members are both named `/`: the first linker member
//! (big-endian offsets, kept for compatibility) and the second linker
//! member (little-endian, sorted). A member named `//` holds the long
//! names, each terminated by a NUL (an ELF archive ends them with
//! `/\n` instead); a member named `/<offset>` has its name there.

use crate::error::{ParseError, need};
use crate::le::{decimal, put, put_decimal, until_nul};

mod import_object;
mod linker;

pub use import_object::*;
pub use linker::{FirstLinkerMember, LinkerSymbols, SecondLinkerMember};

/// The eight bytes an archive starts with.
pub const IMAGE_ARCHIVE_START: [u8; 8] = *b"!<arch>\n";
/// The end marker of every member header.
pub const IMAGE_ARCHIVE_END: [u8; 2] = *b"`\n";
/// The byte that pads a member's data to an even size.
pub const IMAGE_ARCHIVE_PAD: u8 = b'\n';
/// The name field of both linker members.
pub const IMAGE_ARCHIVE_LINKER_MEMBER: [u8; 16] = *b"/               ";
/// The name field of the long names member.
pub const IMAGE_ARCHIVE_LONGNAMES_MEMBER: [u8; 16] = *b"//              ";

/// A member's name field, decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemberName<'a> {
    /// `/`: the first or the second linker member.
    Linker,
    /// `//`: the long names member.
    LongNames,
    /// `/<offset>`: the name is at this offset in the long names.
    Long(u32),
    /// `/<...>/` and other `/`-led names the specification does not
    /// define, such as `/<ECSYMBOLS>/` of an ARM64EC library.
    Reserved(&'a [u8]),
    /// `name/`: the name itself, without the `/`.
    Short(&'a [u8]),
}

/// A member header, its numeric fields kept as stored except `Size`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MemberHeader {
    /// `Name`.
    pub name: [u8; 16],
    /// `Date`.
    pub date: [u8; 12],
    /// `UserID`.
    pub user_id: [u8; 6],
    /// `GroupID`.
    pub group_id: [u8; 6],
    /// `Mode`.
    pub mode: [u8; 8],
    /// `Size`, decoded.
    pub size: u32,
}

fn field<const N: usize>(b: &[u8]) -> [u8; N] {
    let mut f = [0u8; N];
    f.copy_from_slice(&b[..N]);
    f
}

fn trim(b: &[u8]) -> &[u8] {
    let end = b.iter().rposition(|&c| c != b' ').map_or(0, |i| i + 1);
    &b[..end]
}

impl MemberHeader {
    /// On-disk size.
    pub const SIZE: usize = 60;

    /// A header with `name` and `size`, date `0`, empty user and group
    /// IDs and mode `0`, so the output does not depend on when or by
    /// whom it was written.
    pub fn new(name: [u8; 16], size: u32) -> Self {
        Self {
            name,
            date: *b"0           ",
            user_id: *b"      ",
            group_id: *b"      ",
            mode: *b"0       ",
            size,
        }
    }

    /// Decode the header at the start of `b`, checking the end marker
    /// and the size.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        if b[58..60] != IMAGE_ARCHIVE_END {
            return Err(ParseError::BadMemberHeader);
        }
        let size = decimal(trim(&b[48..58])).ok_or(ParseError::BadMemberHeader)?;
        Ok(Self {
            name: field(b),
            date: field(&b[16..]),
            user_id: field(&b[28..]),
            group_id: field(&b[34..]),
            mode: field(&b[40..]),
            size,
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [b' '; Self::SIZE];
        put(&mut o, 0, &self.name);
        put(&mut o, 16, &self.date);
        put(&mut o, 28, &self.user_id);
        put(&mut o, 34, &self.group_id);
        put(&mut o, 40, &self.mode);
        // ten digits always hold a u32
        put_decimal(&mut o[48..58], self.size);
        put(&mut o, 58, &IMAGE_ARCHIVE_END);
        o
    }

    /// The name field decoded.
    pub fn name(&self) -> Result<MemberName<'_>, ParseError> {
        let n = trim(&self.name);
        Ok(match n {
            b"/" => MemberName::Linker,
            b"//" => MemberName::LongNames,
            [b'/', d, ..] if d.is_ascii_digit() => {
                MemberName::Long(decimal(&n[1..]).ok_or(ParseError::BadLongName)?)
            }
            [b'/', ..] => MemberName::Reserved(n),
            [name @ .., b'/'] => MemberName::Short(name),
            _ => MemberName::Short(n),
        })
    }

    /// A name field `name/`; `None` when `name` is empty (the field
    /// would read back as [`MemberName::Linker`]), longer than 15
    /// bytes, or holds a `/`.
    pub fn short_name(name: &[u8]) -> Option<[u8; 16]> {
        if name.is_empty() || name.len() > 15 || name.contains(&b'/') {
            return None;
        }
        let mut f = [b' '; 16];
        f[..name.len()].copy_from_slice(name);
        f[name.len()] = b'/';
        Some(f)
    }

    /// A name field `/<offset>` into the long names.
    pub fn long_name(offset: u32) -> [u8; 16] {
        let mut f = [b' '; 16];
        f[0] = b'/';
        put_decimal(&mut f[1..], offset);
        f
    }
}

/// The NUL-terminated name at `offset` in the long names member's
/// data.
pub fn long_member_name(long_names: &[u8], offset: u32) -> Result<&[u8], ParseError> {
    let rest = long_names
        .get(offset as usize..)
        .filter(|r| !r.is_empty())
        .ok_or(ParseError::BadStringOffset(offset))?;
    until_nul(rest).ok_or(ParseError::Unterminated)
}

/// The members of an archive, in file order.
#[derive(Debug, Clone)]
pub struct Members<'a> {
    archive: &'a [u8],
    at: usize,
}

/// One archive member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Member<'a> {
    /// The file offset of its header, what the linker members point
    /// at.
    pub offset: u32,
    /// Its header.
    pub header: MemberHeader,
    /// Its data, without the pad byte.
    pub data: &'a [u8],
}

/// Walk the members of `archive`, checking the signature first. A
/// member whose header starts past `u32::MAX` yields
/// [`ParseError::MemberOffsetOverflow`]: the linker members store
/// member offsets as `u32`, so no archive can reference it.
pub fn members(archive: &[u8]) -> Result<Members<'_>, ParseError> {
    need(archive, IMAGE_ARCHIVE_START.len())?;
    if archive[..8] != IMAGE_ARCHIVE_START {
        return Err(ParseError::BadArchiveMagic);
    }
    Ok(Members { archive, at: 8 })
}

impl<'a> Iterator for Members<'a> {
    type Item = Result<Member<'a>, ParseError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.at >= self.archive.len() {
            return None;
        }
        let offset = self.at;
        let rest = &self.archive[offset..];
        let step = member_offset(offset).and_then(|at| {
            let header = MemberHeader::parse(rest)?;
            let end = MemberHeader::SIZE + header.size as usize;
            need(rest, end)?;
            Ok((at, header, end))
        });
        let (at, header, end) = match step {
            Ok(v) => v,
            Err(e) => {
                self.at = self.archive.len();
                return Some(Err(e));
            }
        };
        self.at = offset + end + (end & 1);
        Some(Ok(Member {
            offset: at,
            header,
            data: &rest[MemberHeader::SIZE..end],
        }))
    }
}

impl core::iter::FusedIterator for Members<'_> {}

/// `offset` as the `u32` a linker member stores.
fn member_offset(offset: usize) -> Result<u32, ParseError> {
    u32::try_from(offset).map_err(|_| ParseError::MemberOffsetOverflow)
}

#[cfg(test)]
mod tests;
