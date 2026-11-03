//! An ELF member in the format-neutral records of
//! [`crate::member_record`]: sections classified by `sh_flags` and
//! `sh_type`, `SHT_RELA` rows by AArch64 or x86-64 relocation type,
//! symbol rows by binding and `st_shndx`.

use torajs_elf::{
    Elf64Shdr, R_AARCH64_ABS32, R_AARCH64_ABS64, R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_GOT_PAGE,
    R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_CALL26, R_AARCH64_JUMP26, R_AARCH64_LD64_GOT_LO12_NC,
    R_AARCH64_LDST8_ABS_LO12_NC, R_AARCH64_LDST16_ABS_LO12_NC, R_AARCH64_LDST32_ABS_LO12_NC,
    R_AARCH64_LDST64_ABS_LO12_NC, R_AARCH64_LDST128_ABS_LO12_NC, R_AARCH64_NONE, R_AARCH64_PREL32,
    R_AARCH64_PREL64, R_AARCH64_TLSLE_ADD_TPREL_HI12, R_AARCH64_TLSLE_ADD_TPREL_LO12,
    R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, R_X86_64_64, R_X86_64_GOTPCREL, R_X86_64_GOTPCRELX,
    R_X86_64_NONE, R_X86_64_PC32, R_X86_64_PLT32, R_X86_64_REX_GOTPCRELX, R_X86_64_TPOFF32,
    SHF_ALLOC, SHF_EXECINSTR, SHF_TLS, SHF_WRITE, SHT_FINI_ARRAY, SHT_INIT_ARRAY, SHT_NOBITS,
    SHT_PREINIT_ARRAY, STB_LOCAL, STB_WEAK, STT_TLS,
};
use torajs_rtimage::archive::ArMember;

use crate::elf::read::gotpcrelx::gotpcrelx_kind;
use crate::elf::read::member_obj::{
    ElfMachine, ElfMemberError, ElfMemberObj, ElfSection, SymSection,
};
use crate::member_record::{
    MemberObject, RelocKind, RelocRecord, RelocTarget, SectionKind, SectionRecord, SymbolPlace,
    SymbolRecord, SymbolScope,
};

/// What an ELF section holds, by its flags and type.
pub(crate) fn section_kind(name: &[u8], h: &Elf64Shdr) -> SectionKind {
    let nobits = h.kind == SHT_NOBITS;
    if h.flags & SHF_ALLOC == 0 {
        SectionKind::NonAlloc
    } else if h.kind == SHT_INIT_ARRAY {
        SectionKind::InitArray
    } else if h.kind == SHT_PREINIT_ARRAY {
        SectionKind::PreinitArray
    } else if h.kind == SHT_FINI_ARRAY {
        SectionKind::FiniArray
    } else if name.starts_with(b".ctors") || name.starts_with(b".dtors") {
        SectionKind::CtorsDtors
    } else if h.flags & SHF_TLS != 0 {
        if nobits {
            SectionKind::TlsBss
        } else {
            SectionKind::TlsData
        }
    } else if h.flags & SHF_EXECINSTR != 0 {
        SectionKind::Text
    } else if nobits {
        SectionKind::Bss
    } else if h.flags & SHF_WRITE != 0 {
        SectionKind::Data
    } else if name.starts_with(b".eh_frame") {
        SectionKind::Unwind
    } else {
        SectionKind::ReadOnly
    }
}

fn section_record<'o>(s: &ElfSection<'o>) -> SectionRecord<'o> {
    SectionRecord {
        ordinal: s.index,
        name: s.name,
        segment: &[],
        kind: section_kind(s.name, &s.header),
        size: s.header.size,
        // sh_addralign is the alignment itself, 0 and 1 both meaning none
        align_log2: s.header.addralign.max(1).trailing_zeros() as u8,
        has_file_bytes: s.header.has_file_bytes(),
        addr: 0,
    }
}

/// The neutral kind of an AArch64 relocation type; `None` for one
/// this link does not patch.
fn aarch64_reloc_kind(r_type: u32) -> Option<RelocKind> {
    Some(match r_type {
        R_AARCH64_CALL26 | R_AARCH64_JUMP26 => RelocKind::Branch26,
        R_AARCH64_ADR_PREL_PG_HI21 => RelocKind::PageHi21,
        R_AARCH64_ADD_ABS_LO12_NC
        | R_AARCH64_LDST8_ABS_LO12_NC
        | R_AARCH64_LDST16_ABS_LO12_NC
        | R_AARCH64_LDST32_ABS_LO12_NC
        | R_AARCH64_LDST64_ABS_LO12_NC
        | R_AARCH64_LDST128_ABS_LO12_NC => RelocKind::PageLo12,
        R_AARCH64_ADR_GOT_PAGE => RelocKind::GotPageHi21,
        R_AARCH64_LD64_GOT_LO12_NC => RelocKind::GotPageLo12,
        R_AARCH64_TLSLE_ADD_TPREL_HI12 => RelocKind::TlsHi,
        R_AARCH64_TLSLE_ADD_TPREL_LO12 => RelocKind::TlsLo,
        R_AARCH64_TLSLE_ADD_TPREL_LO12_NC => RelocKind::TlsLoNc,
        R_AARCH64_ABS64 => RelocKind::Abs64,
        R_AARCH64_ABS32 => RelocKind::Abs32,
        R_AARCH64_PREL32 => RelocKind::Prel32,
        R_AARCH64_PREL64 => RelocKind::Prel64,
        _ => return None,
    })
}

/// The neutral kind of an x86-64 relocation type with `addend`, whose
/// field starts at `site` of the section's `code`; `None` for one this
/// link does not patch. A `GOTPCRELX` site's kind depends on the
/// instruction it ends.
fn x86_64_reloc_kind(r_type: u32, addend: i64, code: &[u8], site: usize) -> Option<RelocKind> {
    Some(match r_type {
        R_X86_64_PC32 | R_X86_64_PLT32 => RelocKind::Rel32,
        R_X86_64_64 => RelocKind::Abs64,
        R_X86_64_GOTPCREL => RelocKind::GotPcRel32,
        R_X86_64_GOTPCRELX => gotpcrelx_kind(false, addend, code, site),
        R_X86_64_REX_GOTPCRELX => gotpcrelx_kind(true, addend, code, site),
        R_X86_64_TPOFF32 => RelocKind::TpOff32,
        _ => return None,
    })
}

impl<'a> MemberObject<'a> for ElfMemberObj<'a> {
    type Error = ElfMemberError;

    fn parse(member: ArMember<'a>) -> Result<Self, ElfMemberError> {
        ElfMemberObj::parse(member)
    }

    /// Section 0, the null header, is left out.
    fn section_records(&self) -> Vec<SectionRecord<'_>> {
        self.sections().iter().skip(1).map(section_record).collect()
    }

    /// `R_AARCH64_NONE` / `R_X86_64_NONE` rows are left out.
    fn reloc_records(&self, ordinal: u32) -> Result<Vec<RelocRecord>, ElfMemberError> {
        // an x86-64 GOTPCRELX kind reads the instruction its field ends
        let (none, code) = match self.machine {
            ElfMachine::Aarch64 => (R_AARCH64_NONE, &[][..]),
            ElfMachine::X86_64 => (R_X86_64_NONE, self.payload(ordinal)?),
        };
        let mut out = Vec::new();
        for r in self.relocs_of(ordinal)? {
            let r_type = r.rela.r_type();
            if r_type == none {
                continue;
            }
            let unsupported = || ElfMemberError::UnsupportedReloc {
                member: self.name.to_string(),
                section: ordinal,
                offset: r.rela.offset,
                r_type,
            };
            let site = u32::try_from(r.rela.offset).map_err(|_| unsupported())?;
            let kind = match self.machine {
                ElfMachine::Aarch64 => aarch64_reloc_kind(r_type),
                ElfMachine::X86_64 => x86_64_reloc_kind(r_type, r.rela.addend, code, site as usize),
            }
            .ok_or_else(unsupported)?;
            out.push(RelocRecord {
                site,
                target: RelocTarget::Symbol(r.rela.sym()),
                kind,
                addend: r.rela.addend,
            });
        }
        Ok(out)
    }

    fn symbol_records(&self) -> Result<Vec<SymbolRecord<'_>>, ElfMemberError> {
        self.symbol_table()
    }
}

impl<'a> ElfMemberObj<'a> {
    /// [`MemberObject::section_records`] by ordinal, section 0 `None`,
    /// borrowing the member's bytes rather than the object.
    pub(crate) fn section_table(&self) -> Vec<Option<SectionRecord<'a>>> {
        let mut out = vec![None];
        out.extend(
            self.sections()
                .iter()
                .skip(1)
                .map(|s| Some(section_record(s))),
        );
        out
    }

    /// [`MemberObject::symbol_records`], borrowing the member's bytes:
    /// row `i + 1` of the table is `symbols[i]`.
    pub(crate) fn symbol_table(&self) -> Result<Vec<SymbolRecord<'a>>, ElfMemberError> {
        self.symbols()?
            .into_iter()
            .zip(1u32..)
            .map(|(s, index)| {
                let place = match s.section {
                    SymSection::Undefined => SymbolPlace::Undefined,
                    SymSection::Absolute => SymbolPlace::Absolute(s.sym.value),
                    SymSection::Common => SymbolPlace::Common {
                        size: s.sym.size,
                        align: s.sym.value,
                    },
                    SymSection::Index(ordinal) => SymbolPlace::Section {
                        ordinal,
                        offset: s.sym.value,
                    },
                    SymSection::Reserved(shndx) => {
                        return Err(ElfMemberError::ReservedSymbolSection { index, shndx });
                    }
                };
                let scope = match s.sym.bind() {
                    STB_LOCAL => SymbolScope::Local,
                    STB_WEAK => SymbolScope::Weak,
                    _ => SymbolScope::Global,
                };
                Ok(SymbolRecord {
                    index,
                    name: s.name,
                    scope,
                    place,
                    is_tls: s.sym.kind() == STT_TLS,
                })
            })
            .collect()
    }
}
