//! A TLV descriptor's `offset` word: where its variable sits in the
//! per-thread block. The loader (dyld, or the prelinked image's own)
//! builds that block from one template, the span from the first
//! `__thread_data` / `__thread_bss` byte to the last, and hands a
//! thread `block + offset`. In the object file the word is an
//! `UNSIGNED` reloc naming the variable's initial value
//! (`_v$tlv$init`), so the linker resolves it relative to the
//! template's start, not as an address.

use std::collections::BTreeMap;

use torajs_macho::ARM64_RELOC_UNSIGNED;

use crate::archive_link::{ArchiveLayout, member_data_layouts};
use crate::archives_merge::MergedArchives;
use crate::macho::read::member_resolve::resolve_local_nsect;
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

/// The template of `layout`'s TLV descriptors; `None` without any.
pub(crate) fn tlv_template(
    layout: &ArchiveLayout,
    merged: &MergedArchives<'_>,
    sym_table: &dyn SymLookup,
) -> Result<Option<TlvTemplate>, String> {
    if layout.tlv_descriptors.is_empty() {
        return Ok(None);
    }
    let (start, end) = span(layout, &[b"__thread_data", b"__thread_bss"])
        .ok_or_else(|| "TLV descriptors without thread-local sections".to_string())?;
    let init = span(layout, &[b"__thread_data"]).unwrap_or((start, start));
    let member_index: BTreeMap<(usize, usize), usize> = (layout.member_layouts.iter())
        .enumerate()
        .map(|(i, m)| (m.key, i))
        .collect();
    let offsets = (layout.tlv_descriptors.iter())
        .map(|d| Ok(descriptor_init(layout, merged, sym_table, &member_index, d)? - start))
        .collect::<Result<_, String>>()?;
    Ok(Some(TlvTemplate {
        span: (start, end),
        init,
        offsets,
    }))
}

/// Address of the initial value the descriptor's `offset` reloc names,
/// in-place addend included.
fn descriptor_init(
    layout: &ArchiveLayout,
    merged: &MergedArchives<'_>,
    sym_table: &dyn SymLookup,
    member_index: &BTreeMap<(usize, usize), usize>,
    d: &TlvDescriptorLayout,
) -> Result<u64, String> {
    let mi = member_index[&d.member_key];
    let m = &layout.member_layouts[mi];
    let member = &merged.member(m.key.0, m.key.1);
    let data_sections = member_data_layouts(layout, mi);
    let sec = data_sections
        .iter()
        .find(|s| s.section_index == d.section_index)
        .ok_or_else(|| format!("TLV section missing in {}", member.name))?;
    let r_address = (d.offset_slot_vaddr - sec.final_vaddr) as u32;
    let obj = merged
        .obj(m.key.0, m.key.1)
        .map_err(|e| format!("{}: {e:?}", member.name))?;
    let relocs = obj
        .section_relocs(sec.section_index)
        .map_err(|e| format!("{} TLV relocs: {e:?}", member.name))?;
    // `UNSIGNED` is 0 in every instruction set's numbering
    let r = relocs
        .iter()
        .find(|r| r.r_address == r_address && r.r_type == ARM64_RELOC_UNSIGNED && r.r_extern == 1)
        .ok_or_else(|| format!("TLV offset without reloc in {}", member.name))?;
    let symtab = obj
        .symtab()
        .map_err(|e| format!("{} symtab: {e:?}", member.name))?;
    let name = obj
        .sym_name(&symtab, r.r_symbolnum)
        .map_err(|e| format!("{} TLV name: {e:?}", member.name))?;
    let target = sym_table
        .vaddr(name)
        .or_else(|| {
            resolve_local_nsect(
                obj.sym(&symtab, r.r_symbolnum),
                m.vaddr,
                &m.non_text_sections,
                data_sections,
            )
        })
        .ok_or_else(|| format!("TLV initial value {name} unresolved"))?;
    let src = r_address as usize;
    let payload = obj.payload(sec.section_index);
    let addend = u64::from_le_bytes(payload[src..src + 8].try_into().unwrap());
    Ok(target.wrapping_add(addend))
}
