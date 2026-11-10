//! An x64 COFF relocatable object read out of a `.lib` member: its
//! section headers with long names resolved through the string table,
//! its symbol table rows with their auxiliary records, and each
//! section's relocations and file bytes.

use torajs_pe::{
    CoffFileHeader, CoffRelocation, CoffSymbol, IMAGE_FILE_MACHINE_AMD64,
    IMAGE_SCN_CNT_UNINITIALIZED_DATA, IMAGE_SCN_LNK_NRELOC_OVFL, ImportObjectHeader, Name,
    ParseError, SectionHeader, StringTable,
};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::member_name::MemberName;

/// Why a member is not an object this reader takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoffMemberError {
    /// A header or table record does not decode.
    Parse(ParseError),
    /// The file header's machine is not `IMAGE_FILE_MACHINE_AMD64`.
    UnsupportedMachine { machine: u16 },
    /// The member starts with the anonymous-object signatures: an
    /// import object (version 0, the archive reader's to read) or a
    /// `/bigobj` object (version 2), whose 32-bit section numbers this
    /// reader does not take.
    AnonymousObject { version: u16 },
    /// A table (`what`) runs past the end of the member.
    Truncated { what: &'static str },
    /// A section ordinal that names no section header.
    NoSection { ordinal: u32 },
    /// A relocation type the link does not patch, or one whose field
    /// runs past its section's bytes.
    UnsupportedReloc {
        member: String,
        section: u32,
        offset: u32,
        kind: u16,
    },
    /// Symbol row `index` is in a section number no object uses
    /// (`0xff00..=0xfffd`).
    ReservedSymbolSection { index: u32, number: u16 },
    /// A relocation or a weak external names symbol table row `index`,
    /// which is past the table or an auxiliary record.
    BadSymbolIndex { index: u32 },
}

impl From<ParseError> for CoffMemberError {
    fn from(e: ParseError) -> Self {
        CoffMemberError::Parse(e)
    }
}

/// One section header, its name resolved.
#[derive(Debug, Clone, Copy)]
pub struct CoffSection<'a> {
    /// 1-based, the number symbols and relocations name it by.
    pub ordinal: u32,
    pub name: &'a [u8],
    pub header: SectionHeader,
}

/// One symbol table row, its name resolved.
#[derive(Debug, Clone, Copy)]
pub struct CoffSymbolRow<'a> {
    /// Position in the table counting auxiliary records, what a
    /// relocation's `SymbolTableIndex` names.
    pub index: u32,
    pub name: &'a [u8],
    pub sym: CoffSymbol,
    /// The auxiliary records after the row, 18 bytes each.
    pub aux: &'a [u8],
}

/// An x64 COFF member object, headers decoded, payloads borrowed.
#[derive(Debug)]
pub struct CoffMemberObj<'a> {
    pub name: MemberName<'a>,
    pub header: CoffFileHeader,
    data: &'a [u8],
    sections: Vec<CoffSection<'a>>,
    strings: StringTable<'a>,
}

fn truncated(what: &'static str) -> CoffMemberError {
    CoffMemberError::Truncated { what }
}

/// The name a field decodes to: a short one is cut from `field`, the
/// field's own bytes in the member, so it borrows the member.
fn name_of<'a>(
    name: Name<'_>,
    field: &'a [u8],
    strings: &StringTable<'a>,
) -> Result<&'a [u8], ParseError> {
    match name {
        Name::Short(s) => Ok(&field[..s.len()]),
        Name::Long(at) => strings.get(at),
    }
}

impl<'a> CoffMemberObj<'a> {
    /// Decode `member`'s file header, string table and section headers.
    pub fn parse(member: ArMember<'a>) -> Result<Self, CoffMemberError> {
        let data = member.data;
        if ImportObjectHeader::has_signature(data) {
            let version = data
                .get(4..6)
                .map_or(0, |v| u16::from_le_bytes([v[0], v[1]]));
            return Err(CoffMemberError::AnonymousObject { version });
        }
        let header = CoffFileHeader::parse(data)?;
        if header.machine != IMAGE_FILE_MACHINE_AMD64 {
            return Err(CoffMemberError::UnsupportedMachine {
                machine: header.machine,
            });
        }
        let strings = match header.string_table_offset() {
            Some(at) => StringTable::parse(data.get(at as usize..).ok_or(truncated("symbols"))?)?,
            None => StringTable::parse(&[])?,
        };
        let first = CoffFileHeader::SIZE + usize::from(header.size_of_optional_header);
        let sections = (0..usize::from(header.number_of_sections))
            .map(|i| {
                let at = first + i * SectionHeader::SIZE;
                let field = data.get(at..).ok_or(truncated("section headers"))?;
                let header = SectionHeader::parse(field)?;
                Ok(CoffSection {
                    ordinal: i as u32 + 1,
                    name: name_of(header.name()?, field, &strings)?,
                    header,
                })
            })
            .collect::<Result<_, CoffMemberError>>()?;
        Ok(Self {
            name: member.name,
            header,
            data,
            sections,
            strings,
        })
    }

    /// Every section in ordinal order.
    pub fn sections(&self) -> &[CoffSection<'a>] {
        &self.sections
    }

    /// The section with 1-based `ordinal`.
    pub fn section(&self, ordinal: u32) -> Result<&CoffSection<'a>, CoffMemberError> {
        ordinal
            .checked_sub(1)
            .and_then(|i| self.sections.get(i as usize))
            .ok_or(CoffMemberError::NoSection { ordinal })
    }

    /// The file bytes of section `ordinal`; empty for uninitialized
    /// data, which has none.
    pub fn payload(&self, ordinal: u32) -> Result<&'a [u8], CoffMemberError> {
        let h = &self.section(ordinal)?.header;
        if h.characteristics & IMAGE_SCN_CNT_UNINITIALIZED_DATA != 0 {
            return Ok(&[]);
        }
        self.data
            .get(h.pointer_to_raw_data as usize..)
            .and_then(|r| r.get(..h.size_of_raw_data as usize))
            .ok_or(truncated("section payload"))
    }

    /// The relocation records of section `ordinal` in table order. A
    /// section with more than 65535 has `IMAGE_SCN_LNK_NRELOC_OVFL`
    /// set and its first record's `VirtualAddress` holds the count,
    /// that record included.
    pub fn relocs(&self, ordinal: u32) -> Result<Vec<CoffRelocation>, CoffMemberError> {
        let h = &self.section(ordinal)?.header;
        let at = h.pointer_to_relocations as usize;
        let mut count = usize::from(h.number_of_relocations);
        let mut skip = 0;
        if h.characteristics & IMAGE_SCN_LNK_NRELOC_OVFL != 0 && count == 0xffff {
            let head = self.data.get(at..).ok_or(truncated("relocations"))?;
            count = CoffRelocation::parse(head)?.virtual_address as usize;
            skip = 1;
        }
        let table = self
            .data
            .get(at..)
            .and_then(|r| r.get(..count * CoffRelocation::SIZE))
            .ok_or(truncated("relocations"))?;
        table
            .as_chunks::<{ CoffRelocation::SIZE }>()
            .0
            .iter()
            .skip(skip)
            .map(|r| Ok(CoffRelocation::parse(r)?))
            .collect()
    }

    /// Every symbol table row in table order, auxiliary records
    /// attached to the row they follow; empty without a symbol table.
    pub fn symbols(&self) -> Result<Vec<CoffSymbolRow<'a>>, CoffMemberError> {
        let Some(end) = self.header.string_table_offset() else {
            return Ok(Vec::new());
        };
        let table = self
            .data
            .get(self.header.pointer_to_symbol_table as usize..end as usize)
            .ok_or(truncated("symbols"))?;
        let mut out = Vec::new();
        let mut at = 0;
        while at < table.len() {
            let field = &table[at..];
            let sym = CoffSymbol::parse(field)?;
            let aux_end = CoffSymbol::SIZE * (1 + usize::from(sym.number_of_aux_symbols));
            let aux = field
                .get(CoffSymbol::SIZE..aux_end)
                .ok_or(truncated("auxiliary symbols"))?;
            out.push(CoffSymbolRow {
                index: (at / CoffSymbol::SIZE) as u32,
                name: name_of(sym.name(), field, &self.strings)?,
                sym,
                aux,
            });
            at += aux_end;
        }
        Ok(out)
    }
}
