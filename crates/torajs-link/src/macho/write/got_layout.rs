//! The global offset table a Mach-O link lays out for the symbols an
//! x86-64 `GOT` reloc reads: an instruction other than a `movq`
//! (`cmpq _sym@GOTPCREL(%rip), %rax`) cannot take its symbol's address
//! in place of the slot's, and at an ASLR-slid base no 32-bit
//! immediate holds one either, so the slot has to exist, as ld64 lays
//! it out. Each slot is an 8-byte pointer dyld rebases, in `__DATA`
//! right after `__la_symbol_ptr`. A dyld import gets no slot of its
//! own: its address is the one dyld binds into its `__la_symbol_ptr`
//! slot, which the site reads instead (its stub's address, which a
//! rebased slot would hold, is no pointer libSystem hands out). A
//! `GOT_LOAD` of a slotted symbol reads the slot too; every other one
//! becomes a `leaq`.
//!
//! Only an x86-64 link reads its members for these; an arm64 one
//! lays out nothing and reads nothing for it.

use torajs_macho::S_REGULAR;

use super::chained_fixups_starts::RebaseTarget;
use super::data_section_layout::{DataSectionLayout, MergedDataSection};
use super::stubs::LA_PTR_SLOT_SIZE;
use crate::archives_merge::{MergedArchives, RequiredMembers};
use crate::format::{MachO, ObjectFormat};
use crate::layout_types::ArchiveLayoutError;
use crate::macho::read::member_apply::MemberRelocApplyError;
use crate::resolve::{SymLookup, SymTable};

/// One 8-byte pointer per name.
pub(crate) const GOT_SLOT_SIZE: u64 = 8;

/// The names the GOT sites of a link read, each once, by who fills the
/// slot a site reads.
#[derive(Debug, Default)]
pub(crate) struct GotNames {
    /// Each dyld import read, and its position among the link's imports
    /// (its `__la_symbol_ptr` slot's).
    imported: Vec<(String, u64)>,
    /// The other names, sorted: a slot each in the table.
    own: Vec<String>,
}

impl GotNames {
    /// Whether the table has a slot of its own, and so a section.
    pub(crate) fn has_own(&self) -> bool {
        !self.own.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GotLayout {
    /// Each name a GOT site reads and the address of the slot holding
    /// its address, in name order.
    pub slots: SymTable,
    /// The names of the table's own slots, in slot order.
    pub own: Vec<String>,
    pub vaddr: u64,
    pub file_offset: u32,
}

impl GotLayout {
    /// The table's slots for `names` from `vaddr`, at `file_offset` in
    /// the file; an import's slot is its `__la_symbol_ptr` one, those
    /// from `la_ptr_vaddr`.
    pub(crate) fn new(
        names: &GotNames,
        la_ptr_vaddr: u64,
        vaddr: u64,
        file_offset: u32,
    ) -> GotLayout {
        let imported =
            (names.imported.iter()).map(|(n, i)| (n, la_ptr_vaddr + LA_PTR_SLOT_SIZE * i));
        let own =
            (names.own.iter().enumerate()).map(|(i, n)| (n, vaddr + GOT_SLOT_SIZE * i as u64));
        let mut slots = SymTable::new();
        for (name, address) in imported.chain(own) {
            slots.define(
                crate::resolve::Defined::Member(crate::symbol::ImageName::read(name)),
                address,
            );
        }
        GotLayout {
            slots,
            own: names.own.clone(),
            vaddr,
            file_offset,
        }
    }

    pub fn size(&self) -> u64 {
        GOT_SLOT_SIZE * self.own.len() as u64
    }

    /// The `section_64` the table is, `None` when it is empty.
    pub(crate) fn section(&self) -> Option<MergedDataSection> {
        let s = self.data_section()?;
        Some(MergedDataSection {
            sectname: s.sectname,
            segname: s.segname,
            flags: s.flags,
            align: s.align,
            vaddr: s.final_vaddr,
            size: self.size(),
            file_offset: s.final_file_offset,
            has_file_storage: true,
        })
    }

    /// The table as the placement of a data section's bytes.
    pub(crate) fn data_section(&self) -> Option<DataSectionLayout> {
        let name = |s: &[u8]| {
            let mut n = [0u8; 16];
            n[..s.len()].copy_from_slice(s);
            n
        };
        (!self.own.is_empty()).then(|| DataSectionLayout {
            section_index: 0,
            sectname: name(b"__got"),
            segname: name(b"__DATA"),
            member_internal_offset: 0,
            size: self.size() as u32,
            flags: S_REGULAR,
            has_file_storage: true,
            final_file_offset: self.file_offset,
            final_vaddr: self.vaddr,
            member_addr: 0,
            align: 3,
        })
    }

    /// One rebase per slot of the table's own, to the address its name
    /// resolves to, in slot order; `data_seg_vmaddr` is the `__DATA`
    /// segment's base.
    pub(crate) fn rebase_targets(
        &self,
        sym_table: &dyn SymLookup,
        data_seg_vmaddr: u64,
        targets: &mut Vec<RebaseTarget>,
    ) -> Result<(), MemberRelocApplyError> {
        for (i, name) in self.own.iter().enumerate() {
            let slot = self.vaddr + GOT_SLOT_SIZE * i as u64;
            let v = sym_table
                .image_vaddr(crate::symbol::ImageName::read(name))
                .ok_or_else(|| MemberRelocApplyError::UnresolvedSymbol { name: name.clone() })?;
            targets.push((slot - data_seg_vmaddr, v - MachO::IMAGE_BASE));
        }
        Ok(())
    }
}

/// The names the `got_reloc` relocs of the members of `member_keys`
/// read, `required` the link's members and imports; `got_reloc` is the link's
/// [`crate::isa_ops::IsaOps::macho_got_reloc`], and with none no member
/// is read.
pub(crate) fn got_names(
    merged: &MergedArchives<'_>,
    member_keys: &[(usize, usize)],
    got_reloc: Option<u8>,
    required: &RequiredMembers,
) -> Result<GotNames, ArchiveLayoutError> {
    let mut names: Vec<String> = Vec::new();
    let Some(got_reloc) = got_reloc else {
        return Ok(GotNames::default());
    };
    for &(archive_idx, member_idx) in member_keys {
        let err = |err| ArchiveLayoutError::MemberReloc {
            archive_idx,
            member_idx,
            err,
        };
        let obj = merged.obj(archive_idx, member_idx);
        let obj = obj.map_err(|e| err(MemberRelocApplyError::Decode(e)))?;
        let relocs = obj.text_relocs().map_err(|e| err(e.into()))?;
        let mut got = relocs
            .iter()
            .filter(|r| r.r_type == got_reloc && r.r_extern == 1)
            .peekable();
        if got.peek().is_none() {
            continue;
        }
        let symtab = obj.symtab().map_err(err)?;
        for r in got {
            if r.r_symbolnum >= symtab.nsyms {
                return Err(err(MemberRelocApplyError::SymbolnumOutOfRange {
                    r_symbolnum: r.r_symbolnum,
                    nsyms: symtab.nsyms,
                }));
            }
            names.push(
                obj.sym_name(&symtab, r.r_symbolnum)
                    .map_err(err)?
                    .to_string(),
            );
        }
    }
    names.sort_unstable();
    names.dedup();
    let mut got = GotNames::default();
    for n in names {
        match required.dyld_imports.keys().position(|k| *k == n) {
            Some(i) => got.imported.push((n, i as u64)),
            None => got.own.push(n),
        }
    }
    Ok(got)
}

#[cfg(test)]
mod tests {
    use super::{GotLayout, GotNames};
    use crate::resolve::SymTable;

    /// An import's site reads its `__la_symbol_ptr` slot, which dyld
    /// binds; only the other names get slots, and rebases, of the
    /// table's own.
    #[test]
    fn an_import_reads_its_bound_slot_and_others_get_their_own() {
        let names = GotNames {
            imported: vec![("_free".into(), 2)],
            own: vec!["_a".into(), "_b".into()],
        };
        let (la, at) = (0x1_0000_8000, 0x1_0000_8020);
        let got = GotLayout::new(&names, la, at, 0x8020);
        let want = [("_a", at), ("_b", at + 8), ("_free", la + 16)];
        let want = SymTable::test_addresses(want.iter().copied());
        assert_eq!(got.slots, want);
        assert_eq!(got.size(), 16);
        let syms = SymTable::test_addresses([("_a", 0x1_0000_4000), ("_b", 0x1_0000_4100)]);
        let mut targets = Vec::new();
        got.rebase_targets(&syms, 0x1_0000_8000, &mut targets)
            .unwrap();
        assert_eq!(targets, [(0x20, 0x4000), (0x28, 0x4100)]);
        let none = GotLayout::new(
            &GotNames {
                imported: names.imported,
                own: Vec::new(),
            },
            la,
            at,
            0x8020,
        );
        assert_eq!((none.size(), none.section().is_none()), (0, true));
    }
}
