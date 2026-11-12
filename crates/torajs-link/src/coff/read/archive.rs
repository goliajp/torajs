//! COFF archives (`.lib`), the form rustc writes a staticlib in for an
//! MSVC target.
//!
//! The member headers are the `ar` ones; the names differ from a GNU
//! archive's in that a long name in the `//` member ends with a NUL.
//! The first two members, both named `/`, are the linker members; the
//! second (little-endian, sorted) is read when present, the first
//! otherwise. A member is an object or, when it starts with the import
//! object signatures, a short import.

use std::collections::HashMap;

use torajs_pe::{
    FirstLinkerMember, ImportObjectHeader, LinkerSymbols, MemberName as PeName, ParseError,
    SecondLinkerMember, long_member_name, members,
};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::member_name::MemberName;

use super::import::{CoffImportError, ShortImport};

/// Why bytes are not a COFF archive this reader takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoffArError {
    /// The signature, a member header or a linker member does not
    /// decode.
    Parse(ParseError),
    /// A `/N` name at `offset` comes before the `//` member.
    LongNameBeforeTable { offset: u32 },
    /// A member name is not UTF-8.
    NameNotUtf8 { offset: u32 },
    /// The short import at `offset` does not decode.
    Import { offset: u32, error: CoffImportError },
    /// A linker member entry names no member: `value` is a file offset
    /// (first linker member) or a 1-based index (second).
    BadIndex { symbol: String, value: u32 },
}

impl From<ParseError> for CoffArError {
    fn from(e: ParseError) -> Self {
        CoffArError::Parse(e)
    }
}

/// One member past the linker and long names members.
#[derive(Debug, Clone, Copy)]
pub enum CoffArMember<'a> {
    Object(ArMember<'a>),
    Import {
        member: ArMember<'a>,
        import: ShortImport<'a>,
    },
}

impl<'a> CoffArMember<'a> {
    /// Read `member` as an object or, when it starts with the import
    /// object signatures and version 0, a short import.
    pub fn classify(member: ArMember<'a>) -> Result<Self, CoffImportError> {
        let is_import = ImportObjectHeader::has_signature(member.data)
            && ImportObjectHeader::parse(member.data).is_ok_and(|h| h.version == 0);
        if !is_import {
            return Ok(CoffArMember::Object(member));
        }
        let import = ShortImport::parse(member.data)?;
        Ok(CoffArMember::Import { member, import })
    }

    /// The member's name and bytes, as the archive holds them.
    pub fn raw(&self) -> ArMember<'a> {
        match *self {
            CoffArMember::Object(member) | CoffArMember::Import { member, .. } => member,
        }
    }
}

/// A `.lib`, its members in file order and its symbol index.
#[derive(Debug, Clone)]
pub struct CoffArchive<'a> {
    pub members: Vec<CoffArMember<'a>>,
    /// Each name the linker member lists, with the position in
    /// `members` of the member that defines it.
    pub index: Vec<(&'a [u8], usize)>,
}

/// The linker members, kept until every member's offset is known.
#[derive(Default)]
struct LinkerMembers<'a> {
    first: Option<FirstLinkerMember<'a>>,
    second: Option<SecondLinkerMember<'a>>,
}

/// Read every member of `bytes`.
pub fn parse_coff_archive(bytes: &[u8]) -> Result<CoffArchive<'_>, CoffArError> {
    let mut out = Vec::new();
    let mut at_offset = HashMap::new();
    let mut linker = LinkerMembers::default();
    let mut long_names: Option<&[u8]> = None;
    for m in members(bytes)? {
        let m = m?;
        let raw = match m.header.name()? {
            PeName::Linker if linker.first.is_none() => {
                linker.first = Some(FirstLinkerMember::parse(m.data)?);
                continue;
            }
            PeName::Linker => {
                linker.second = Some(SecondLinkerMember::parse(m.data)?);
                continue;
            }
            PeName::LongNames => {
                long_names = Some(m.data);
                continue;
            }
            // `/<ECSYMBOLS>/` and the like: no object
            PeName::Reserved(_) => continue,
            PeName::Short(name) => {
                // the name borrows the header copy; take it from the file
                let at = m.offset as usize;
                &bytes[at..at + name.len()]
            }
            PeName::Long(off) => {
                let table =
                    long_names.ok_or(CoffArError::LongNameBeforeTable { offset: m.offset })?;
                long_member_name(table, off)?
            }
        };
        let name = std::str::from_utf8(raw)
            .map(MemberName::new)
            .map_err(|_| CoffArError::NameNotUtf8 { offset: m.offset })?;
        at_offset.insert(m.offset, out.len());
        let member = ArMember { name, data: m.data };
        let member = CoffArMember::classify(member).map_err(|error| CoffArError::Import {
            offset: m.offset,
            error,
        })?;
        out.push(member);
    }
    let index = linker.index(&at_offset)?;
    Ok(CoffArchive {
        members: out,
        index,
    })
}

impl<'a> LinkerMembers<'a> {
    /// The symbol index, member file offsets turned into positions.
    fn index(
        &self,
        at_offset: &HashMap<u32, usize>,
    ) -> Result<Vec<(&'a [u8], usize)>, CoffArError> {
        let resolve = |symbols: LinkerSymbols<'a>,
                       to_offset: &dyn Fn(u32) -> Option<u32>|
         -> Result<Vec<(&'a [u8], usize)>, CoffArError> {
            symbols
                .map(|(name, value)| {
                    to_offset(value)
                        .and_then(|off| at_offset.get(&off).copied())
                        .map(|pos| (name, pos))
                        .ok_or_else(|| CoffArError::BadIndex {
                            symbol: String::from_utf8_lossy(name).into_owned(),
                            value,
                        })
                })
                .collect()
        };
        match (&self.second, &self.first) {
            (Some(second), _) => resolve(second.symbols(), &|i| {
                u16::try_from(i).ok().and_then(|i| second.member_offset(i))
            }),
            (None, Some(first)) => resolve(first.symbols(), &Some::<u32>),
            (None, None) => Ok(Vec::new()),
        }
    }
}
