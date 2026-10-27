//! What one ELF runtime archive holds, counted: members, symbols by
//! kind, relocations by type. Read through the same reader the link
//! will use, so a member it cannot read fails the count.

use std::collections::BTreeMap;

use torajs_elf::STB_LOCAL;

use super::archive::{GnuArError, parse_gnu_archive};
use super::member_obj::{ElfMemberError, ElfMemberObj, SymSection};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CensusError {
    Archive(GnuArError),
    Member(ElfMemberError),
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ArchiveCensus {
    pub members: usize,
    /// The most section headers any one member has.
    pub max_sections: usize,
    /// Non-local symbols with a definition.
    pub defined_globals: usize,
    /// Local symbols with a definition, section symbols included.
    pub defined_locals: usize,
    /// Symbols the member refers to and does not define.
    pub undefined: usize,
    /// Relocation count by `r_type`.
    pub relocs: BTreeMap<u32, usize>,
}

/// Count `archive`'s members; the first member the reader refuses
/// ends the count with its error.
pub fn census(archive: &[u8]) -> Result<ArchiveCensus, CensusError> {
    let mut c = ArchiveCensus::default();
    for member in parse_gnu_archive(archive).map_err(CensusError::Archive)? {
        let obj = ElfMemberObj::parse(member).map_err(CensusError::Member)?;
        c.members += 1;
        c.max_sections = c.max_sections.max(obj.sections().len());
        for s in obj.symbols().map_err(CensusError::Member)? {
            match (s.section, s.sym.bind() == STB_LOCAL) {
                (SymSection::Undefined, _) => c.undefined += 1,
                (_, true) => c.defined_locals += 1,
                (_, false) => c.defined_globals += 1,
            }
        }
        for r in obj.relocs().map_err(CensusError::Member)? {
            *c.relocs.entry(r.rela.r_type()).or_default() += 1;
        }
    }
    Ok(c)
}
