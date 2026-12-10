//! A TLV descriptor's `offset` word: where its variable sits in the
//! per-thread block. The loader (dyld, or the prelinked image's own)
//! builds that block from one template, the span from the first
//! `__thread_data` / `__thread_bss` byte to the last, and hands a
//! thread `block + offset`. In the object file the word is an
//! `UNSIGNED` reloc naming the variable's initial value
//! (`_v$tlv$init`), so the linker resolves it relative to the
//! template's start, not as an address.
//!
//! Every product links std's descriptors, so this runs on every link:
//! each `(member, section)` holding descriptors has its relocs decoded
//! and its payload read once, however many descriptors it holds.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::rc::Rc;

use torajs_macho::ARM64_RELOC_UNSIGNED;

use crate::archive_link::{ArchiveLayout, member_data_layouts};
use crate::archives_merge::MergedArchives;
use crate::layout_types::MemberLayout;
use crate::macho::read::member_apply::MemberRelocApplyError;
use crate::macho::read::member_obj::MemberObj;
use crate::macho::read::member_reloc::MemberRelocError;
use crate::macho::read::member_resolve::{MemberSymtab, resolve_local_nsect};
use crate::macho::write::data_section_layout::DataSectionLayout;
use crate::macho::write::tlv_descriptor_layout::TlvDescriptorLayout;
use crate::resolve::SymLookup;

/// The per-thread template and each descriptor's `offset` word, in
/// `layout.tlv_descriptors` order.
pub(crate) struct TlvTemplate {
    /// `(start, end)` of every `__thread_data` / `__thread_bss` byte.
    pub(crate) span: (u64, u64),
    /// `(start, end)` of the `__thread_data` part; empty at `span.0`
    /// without one.
    pub(crate) init: (u64, u64),
    pub(crate) offsets: Vec<u64>,
}

/// Why a descriptor's `offset` word could not be resolved. `member` is
/// the `(archive_idx, member_idx)` holding the descriptor.
#[derive(Debug)]
pub enum TlvTemplateError {
    /// Descriptors exist but no `__thread_data` / `__thread_bss` does.
    NoThreadSections,
    /// The descriptor's member or section has no layout entry.
    SectionMissing {
        member: (usize, usize),
        section_index: u8,
    },
    Parse {
        member: (usize, usize),
        err: MemberRelocError,
    },
    Symtab {
        member: (usize, usize),
        err: MemberRelocApplyError,
    },
    /// No extern `UNSIGNED` reloc sits on the descriptor's `offset` word.
    NoOffsetReloc {
        member: (usize, usize),
        r_address: u32,
    },
    /// The initial value the reloc names is neither a resolved symbol
    /// nor a local one in a laid-out section.
    Unresolved {
        member: (usize, usize),
        sym_index: u32,
    },
}

/// `(start, end)` of the merged sections named `names`.
fn span(layout: &ArchiveLayout, names: &[&[u8]]) -> Option<(u64, u64)> {
    layout
        .data_merged_sections
        .iter()
        .filter(|s| {
            names
                .iter()
                .any(|n| s.sectname.starts_with(n) && s.sectname[n.len()] == 0)
        })
        .map(|s| (s.vaddr, s.vaddr + s.size))
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

/// One descriptor-holding section of one member, read once.
struct DescriptorSection<'l, 'a> {
    member: &'l MemberLayout,
    data_sections: &'l [DataSectionLayout],
    final_vaddr: u64,
    obj: Rc<MemberObj<'a>>,
    symtab: MemberSymtab,
    /// `r_address -> r_symbolnum` of the extern `UNSIGNED` relocs.
    offset_relocs: BTreeMap<u32, u32>,
    payload: Vec<u8>,
}

/// The template of `layout`'s TLV descriptors; `None` without any.
pub(crate) fn tlv_template(
    layout: &ArchiveLayout,
    merged: &MergedArchives<'_>,
    sym_table: &dyn SymLookup,
) -> Result<Option<TlvTemplate>, TlvTemplateError> {
    if layout.tlv_descriptors.is_empty() {
        return Ok(None);
    }
    let (start, end) = span(layout, &[b"__thread_data", b"__thread_bss"])
        .ok_or(TlvTemplateError::NoThreadSections)?;
    let init = span(layout, &[b"__thread_data"]).unwrap_or((start, start));
    let mut sections: BTreeMap<((usize, usize), u8), DescriptorSection> = BTreeMap::new();
    let mut offsets = Vec::with_capacity(layout.tlv_descriptors.len());
    for d in &layout.tlv_descriptors {
        let s = match sections.entry((d.member_key, d.section_index)) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(descriptor_section(layout, merged, d)?),
        };
        offsets.push(descriptor_init(s, sym_table, d)? - start);
    }
    Ok(Some(TlvTemplate {
        span: (start, end),
        init,
        offsets,
    }))
}

fn descriptor_section<'l, 'a>(
    layout: &'l ArchiveLayout,
    merged: &MergedArchives<'a>,
    d: &TlvDescriptorLayout,
) -> Result<DescriptorSection<'l, 'a>, TlvTemplateError> {
    let member = d.member_key;
    let missing = TlvTemplateError::SectionMissing {
        member,
        section_index: d.section_index,
    };
    let Some(mi) = layout.member_layouts.iter().position(|m| m.key == member) else {
        return Err(missing);
    };
    let data_sections = member_data_layouts(layout, mi);
    let Some(sec) = data_sections
        .iter()
        .find(|s| s.section_index == d.section_index)
    else {
        return Err(missing);
    };
    let obj = merged
        .obj(member.0, member.1)
        .map_err(|err| TlvTemplateError::Parse { member, err })?;
    let offset_relocs = obj
        .section_relocs(sec.section_index)
        .map_err(|err| TlvTemplateError::Parse { member, err })?
        .iter()
        // `UNSIGNED` is 0 in every instruction set's numbering
        .filter(|r| r.r_type == ARM64_RELOC_UNSIGNED && r.r_extern == 1)
        .map(|r| (r.r_address, r.r_symbolnum))
        .collect();
    let symtab = obj
        .symtab()
        .map_err(|err| TlvTemplateError::Symtab { member, err })?;
    Ok(DescriptorSection {
        member: &layout.member_layouts[mi],
        data_sections,
        final_vaddr: sec.final_vaddr,
        payload: obj.payload(sec.section_index),
        obj,
        symtab,
        offset_relocs,
    })
}

/// Address of the initial value the descriptor's `offset` reloc names,
/// in-place addend included.
fn descriptor_init(
    s: &DescriptorSection<'_, '_>,
    sym_table: &dyn SymLookup,
    d: &TlvDescriptorLayout,
) -> Result<u64, TlvTemplateError> {
    let member = d.member_key;
    let r_address = (d.offset_slot_vaddr - s.final_vaddr) as u32;
    let &sym_index = s
        .offset_relocs
        .get(&r_address)
        .ok_or(TlvTemplateError::NoOffsetReloc { member, r_address })?;
    let name = s
        .obj
        .sym_name(&s.symtab, sym_index)
        .map_err(|err| TlvTemplateError::Symtab { member, err })?;
    let target = sym_table
        .image_vaddr(crate::symbol::ImageName::read(name))
        .or_else(|| {
            resolve_local_nsect(
                s.obj.sym(&s.symtab, sym_index),
                s.member.vaddr,
                &s.member.non_text_sections,
                s.data_sections,
            )
        })
        .ok_or(TlvTemplateError::Unresolved { member, sym_index })?;
    let src = r_address as usize;
    let addend = u64::from_le_bytes(s.payload[src..src + 8].try_into().unwrap());
    Ok(target.wrapping_add(addend))
}
