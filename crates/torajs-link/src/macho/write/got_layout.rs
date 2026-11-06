//! The global offset table a Mach-O link lays out for the symbols an
//! x86-64 `GOT` reloc reads: an instruction other than a `movq`
//! (`cmpq _sym@GOTPCREL(%rip), %rax`) cannot take its symbol's address
//! in place of the slot's, and at an ASLR-slid base no 32-bit
//! immediate holds one either, so the slot has to exist, as ld64 lays
//! it out. Each slot is an 8-byte pointer dyld rebases, in `__DATA`
//! right after `__la_symbol_ptr`. A `GOT_LOAD` of a slotted symbol
//! reads the slot too; every other one becomes a `leaq`.
//!
//! Only an x86-64 link reads its members for these; an arm64 one
//! lays out nothing and reads nothing for it.

use torajs_macho::{S_REGULAR, X86_64_RELOC_GOT};

use super::chained_fixups_starts::RebaseTarget;
use super::data_section_layout::{DataSectionLayout, MergedDataSection};
use crate::archives_merge::MergedArchives;
use crate::format::{MachO, ObjectFormat};
use crate::layout_types::ArchiveLayoutError;
use crate::macho::cpu::MachOCpu;
use crate::macho::read::member_apply::MemberRelocApplyError;
use crate::resolve::{SymLookup, SymTable};
use torajs_target::Isa;

/// One 8-byte pointer per name.
pub(crate) const GOT_SLOT_SIZE: u64 = 8;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GotLayout {
    /// Each slotted name and the address of its slot, in name order,
    /// the order the slots are laid out in.
    pub slots: SymTable,
    pub vaddr: u64,
    pub file_offset: u32,
}

impl GotLayout {
    /// The slots for `names` (sorted, once each) from `vaddr`, at
    /// `file_offset` in the file.
    pub(crate) fn new(names: &[String], vaddr: u64, file_offset: u32) -> GotLayout {
        let slots = (names.iter().enumerate())
            .map(|(i, n)| (n.clone(), vaddr + GOT_SLOT_SIZE * i as u64))
            .collect();
        GotLayout {
            slots,
            vaddr,
            file_offset,
        }
    }

    pub fn size(&self) -> u64 {
        GOT_SLOT_SIZE * self.slots.len() as u64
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
        (!self.slots.is_empty()).then(|| DataSectionLayout {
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

    /// One rebase per slot, to the address its name resolves to, in
    /// slot order; `data_seg_vmaddr` is the `__DATA` segment's base.
    pub(crate) fn rebase_targets(
        &self,
        sym_table: &dyn SymLookup,
        data_seg_vmaddr: u64,
        targets: &mut Vec<RebaseTarget>,
    ) -> Result<(), MemberRelocApplyError> {
        for (name, &slot) in &self.slots {
            let v = sym_table
                .vaddr(name)
                .ok_or_else(|| MemberRelocApplyError::UnresolvedSymbol { name: name.clone() })?;
            targets.push((slot - data_seg_vmaddr, v - MachO::IMAGE_BASE));
        }
        Ok(())
    }
}

/// The names the `GOT` relocs of the x86-64 members of `member_keys`
/// read, sorted and once each; none, without reading a member, in a
/// link for another instruction set than x86-64.
pub(crate) fn got_names(
    merged: &MergedArchives<'_>,
    member_keys: &[(usize, usize)],
    isa: Isa,
) -> Result<Vec<String>, ArchiveLayoutError> {
    let mut names: Vec<String> = Vec::new();
    if isa != Isa::X86_64 {
        return Ok(names);
    }
    for &(archive_idx, member_idx) in member_keys {
        let err = |err| ArchiveLayoutError::MemberReloc {
            archive_idx,
            member_idx,
            err,
        };
        let obj = merged.obj(archive_idx, member_idx);
        let obj = obj.map_err(|e| err(MemberRelocApplyError::Decode(e)))?;
        if obj.cpu() != Some(MachOCpu::X86_64) {
            continue;
        }
        let relocs = obj.text_relocs().map_err(|e| err(e.into()))?;
        let mut got = relocs
            .iter()
            .filter(|r| r.r_type == X86_64_RELOC_GOT && r.r_extern == 1)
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
    Ok(names)
}
