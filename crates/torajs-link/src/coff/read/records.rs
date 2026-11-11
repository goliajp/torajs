//! A COFF member in the format-neutral records of
//! [`crate::member_record`]: sections classified by characteristics
//! (and `.tls` by name, the only way COFF marks thread-local data),
//! x64 relocations with their implicit addends read from the patched
//! field, symbol rows by storage class and section number.

use torajs_pe::{
    CoffRelocation, IMAGE_REL_AMD64_ABSOLUTE, IMAGE_REL_AMD64_ADDR32, IMAGE_REL_AMD64_ADDR32NB,
    IMAGE_REL_AMD64_ADDR64, IMAGE_REL_AMD64_REL32, IMAGE_REL_AMD64_REL32_1,
    IMAGE_REL_AMD64_REL32_2, IMAGE_REL_AMD64_REL32_3, IMAGE_REL_AMD64_REL32_4,
    IMAGE_REL_AMD64_REL32_5, IMAGE_REL_AMD64_SECREL, IMAGE_REL_AMD64_SECTION, IMAGE_SCN_CNT_CODE,
    IMAGE_SCN_CNT_UNINITIALIZED_DATA, IMAGE_SCN_LNK_INFO, IMAGE_SCN_LNK_REMOVE,
    IMAGE_SCN_MEM_DISCARDABLE, IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_WRITE, IMAGE_SCN_TYPE_NO_PAD,
    IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_CLASS_WEAK_EXTERNAL, SectionHeader,
};
use torajs_rtimage::archive::ArMember;

use super::group::section_group;
use super::object::{CoffMemberError, CoffMemberObj, CoffSection, CoffSymbolRow};
use crate::member_record::{
    MemberObject, RelocKind, RelocRecord, RelocTarget, SectionKind, SectionRecord, SymbolPlace,
    SymbolRecord, SymbolScope,
};

/// Whether a section named `name` merges into the TLS template.
pub(crate) fn is_tls_section(name: &[u8]) -> bool {
    section_group(name).0 == b".tls"
}

/// What a COFF section holds. Sections the image never maps (linker
/// directives, `.llvm_addrsig`, CodeView `.debug$*`) are `NonAlloc`.
pub(crate) fn section_kind(name: &[u8], c: u32) -> SectionKind {
    let uninit = c & IMAGE_SCN_CNT_UNINITIALIZED_DATA != 0;
    if c & (IMAGE_SCN_LNK_INFO | IMAGE_SCN_LNK_REMOVE | IMAGE_SCN_MEM_DISCARDABLE) != 0 {
        SectionKind::NonAlloc
    } else if is_tls_section(name) {
        if uninit {
            SectionKind::TlsBss
        } else {
            SectionKind::TlsData
        }
    } else if c & (IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE) != 0 {
        SectionKind::Text
    } else if uninit {
        SectionKind::Bss
    } else if c & IMAGE_SCN_MEM_WRITE != 0 {
        SectionKind::Data
    } else {
        SectionKind::ReadOnly
    }
}

/// A section's alignment in bytes: `IMAGE_SCN_TYPE_NO_PAD` is the old
/// spelling of 1, and no `IMAGE_SCN_ALIGN_*` at all means 16.
pub(crate) fn section_align(h: &SectionHeader) -> u32 {
    if h.characteristics & IMAGE_SCN_TYPE_NO_PAD != 0 {
        1
    } else {
        h.alignment().unwrap_or(16)
    }
}

pub(crate) fn section_record<'o>(s: &CoffSection<'o>) -> SectionRecord<'o> {
    let c = s.header.characteristics;
    SectionRecord {
        ordinal: s.ordinal,
        name: s.name,
        segment: &[],
        kind: section_kind(s.name, c),
        size: u64::from(s.header.size_of_raw_data),
        align_log2: section_align(&s.header).trailing_zeros() as u8,
        has_file_bytes: c & IMAGE_SCN_CNT_UNINITIALIZED_DATA == 0,
        addr: 0,
    }
}

/// The neutral kind of an x64 relocation type, the width of the field
/// it patches, and what to add to the field's value for `A`: a
/// `REL32_N` is relative to the end of an instruction that has `N`
/// more bytes after the field. `None` for a type this link does not
/// patch.
pub(crate) fn reloc_kind(kind: u16) -> Option<(RelocKind, usize, i64)> {
    Some(match kind {
        IMAGE_REL_AMD64_ADDR64 => (RelocKind::Abs64, 8, 0),
        IMAGE_REL_AMD64_ADDR32 => (RelocKind::Abs32, 4, 0),
        IMAGE_REL_AMD64_ADDR32NB => (RelocKind::ImageRel32, 4, 0),
        IMAGE_REL_AMD64_REL32
        | IMAGE_REL_AMD64_REL32_1
        | IMAGE_REL_AMD64_REL32_2
        | IMAGE_REL_AMD64_REL32_3
        | IMAGE_REL_AMD64_REL32_4
        | IMAGE_REL_AMD64_REL32_5 => (
            RelocKind::Rel32,
            4,
            -4 - i64::from(kind - IMAGE_REL_AMD64_REL32),
        ),
        IMAGE_REL_AMD64_SECTION => (RelocKind::SectionIndex16, 2, 0),
        IMAGE_REL_AMD64_SECREL => (RelocKind::SecRel32, 4, 0),
        _ => return None,
    })
}

/// `field`, little-endian and sign-extended.
fn signed_le(field: &[u8]) -> i64 {
    let mut b = [0u8; 8];
    b[..field.len()].copy_from_slice(field);
    let shift = 64 - 8 * field.len() as u32;
    (i64::from_le_bytes(b) << shift) >> shift
}

/// Where symbol `row` is defined. Section numbers above
/// `0x7fff` are ordinals up to `0xfeff`, as in LLVM's reader.
fn symbol_place(row: &CoffSymbolRow<'_>) -> Result<SymbolPlace, CoffMemberError> {
    let s = &row.sym;
    Ok(match s.section_number as u16 {
        0 if s.is_common() => {
            let size = u64::from(s.value);
            // a common symbol is aligned to its size, at most 32 bytes
            SymbolPlace::Common {
                size,
                align: size.next_power_of_two().min(32),
            }
        }
        0 => SymbolPlace::Undefined,
        n @ 1..=0xfeff => SymbolPlace::Section {
            ordinal: u32::from(n),
            offset: u64::from(s.value),
        },
        // IMAGE_SYM_ABSOLUTE, IMAGE_SYM_DEBUG
        0xffff | 0xfffe => SymbolPlace::Absolute(u64::from(s.value)),
        number => {
            return Err(CoffMemberError::ReservedSymbolSection {
                index: row.index,
                number,
            });
        }
    })
}

impl<'a> MemberObject<'a> for CoffMemberObj<'a> {
    type Error = CoffMemberError;

    fn parse(member: ArMember<'a>) -> Result<Self, CoffMemberError> {
        CoffMemberObj::parse(member)
    }

    fn section_records(&self) -> Vec<SectionRecord<'_>> {
        self.sections().iter().map(section_record).collect()
    }

    /// `IMAGE_REL_AMD64_ABSOLUTE` rows are left out. COFF keeps the
    /// addend in the field; it is read here, the bias of the type
    /// added.
    fn reloc_records(&self, ordinal: u32) -> Result<Vec<RelocRecord>, CoffMemberError> {
        let bytes = self.payload(ordinal)?;
        let mut out = Vec::new();
        for r in self.relocs(ordinal)? {
            if r.kind == IMAGE_REL_AMD64_ABSOLUTE {
                continue;
            }
            out.push(self.reloc_record(ordinal, bytes, &r)?);
        }
        Ok(out)
    }

    fn symbol_records(&self) -> Result<Vec<SymbolRecord<'_>>, CoffMemberError> {
        self.symbol_table()
    }
}

impl<'a> CoffMemberObj<'a> {
    fn reloc_record(
        &self,
        ordinal: u32,
        bytes: &[u8],
        r: &CoffRelocation,
    ) -> Result<RelocRecord, CoffMemberError> {
        let unsupported = || CoffMemberError::UnsupportedReloc {
            member: self.name.to_string(),
            section: ordinal,
            offset: r.virtual_address,
            kind: r.kind,
        };
        let (kind, width, bias) = reloc_kind(r.kind).ok_or_else(unsupported)?;
        let site = r.virtual_address as usize;
        let field = bytes.get(site..site + width).ok_or_else(unsupported)?;
        Ok(RelocRecord {
            site: r.virtual_address,
            target: RelocTarget::Symbol(r.symbol_table_index),
            kind,
            addend: signed_le(field) + bias,
        })
    }

    /// [`MemberObject::symbol_records`], borrowing the member's bytes.
    /// External rows are `Global`, weak externals `Weak` (undefined,
    /// with a default the [`weak_externals`](Self::weak_externals)
    /// name), every other storage class `Local`.
    pub fn symbol_table(&self) -> Result<Vec<SymbolRecord<'a>>, CoffMemberError> {
        let mut out = Vec::new();
        for row in self.symbols()? {
            let place = symbol_place(&row)?;
            let scope = match row.sym.storage_class {
                IMAGE_SYM_CLASS_EXTERNAL => SymbolScope::Global,
                IMAGE_SYM_CLASS_WEAK_EXTERNAL => SymbolScope::Weak,
                _ => SymbolScope::Local,
            };
            let is_tls = match place {
                SymbolPlace::Section { ordinal, .. } => is_tls_section(self.section(ordinal)?.name),
                _ => false,
            };
            out.push(SymbolRecord {
                index: row.index,
                name: row.name,
                scope,
                place,
                is_tls,
            });
        }
        Ok(out)
    }
}
