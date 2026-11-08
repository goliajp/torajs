//! Member-internal local-symbol resolver — extracted from
//! `member_apply` per file-size hard rule
//! (SD-4c-prereq-c-fix-c5-extract).
//!
//! Hosts [`resolve_local_nsect`] and [`section_slide`] (used by
//! `member_apply::apply_member_relocs` for `r_extern=1` relocs whose
//! target is a `N_SECT` local symbol — rustc's `l_anon.*` panic-
//! string labels, etc.). Pure function — no state, no behaviour
//! change vs the pre-extract inline version.

use torajs_macho::{N_SECT, N_TYPE};

use crate::macho::read::member_obj::{MemberObj, Sym};
use crate::macho::write::data_section_layout::DataSectionLayout;
use crate::macho::write::non_text_layout::NonTextSectionLayout;

/// Sub-view of a parsed `LC_SYMTAB`, the four absolute file offsets +
/// counts the symbol-name resolver needs, shared by
/// `member_symtab::parse_member_symtab` (which owns the parse) and
/// `resolve_local_nsect` (this module).
#[derive(Debug, Clone, Copy)]
pub struct MemberSymtab {
    pub(crate) symoff: u32,
    pub(crate) nsyms: u32,
    pub(crate) stroff: u32,
    pub(crate) strsize: u32,
}

/// Resolve a member's reloc that targets a *local* `N_SECT` symbol
/// (a name in the member's symtab whose `n_type` is `N_SECT` with no
/// `N_EXT` bit — e.g. rustc's `l_anon.*` panic-string labels). The
/// link driver's `sym_table` only carries externally-exported names,
/// so locals fall through to this lookup.
///
/// Returns `None` when the nlist entry isn't a local section symbol
/// or the target section isn't in any of the supplied layouts.
///
/// Lookup order:
/// 1. `non_text_sections` (fix-c1 — only `__TEXT,*` regular).
/// 2. `data_non_text_sections` (fix-c2/c5 — `__DATA,*` regular +
///    zerofill). The symbol's `n_value` is its *object-file* address
///    (`section.addr + intra_offset`); rustc places `__DATA,*`
///    sections after `__text` so `section.addr` (= `member_addr`) is
///    non-zero. Subtract it to recover the intra-section offset before
///    adding the final placement — mirrors swap-2e's
///    [`crate::defined_extern_resolve::section_vaddr_for_sym`]. Without
///    the subtraction a `__bss`-merged static (e.g. LLVM's
///    `__MergedGlobals` holding `UNHANDLED_REJECTION_OCCURRED`)
///    resolves to `final_vaddr + section.addr`, overshooting the
///    `__DATA` segment into `__LINKEDIT` and reading garbage.
/// 3. `n_sect == 1` → assume `__TEXT,__text` and use `member_vaddr`
///    (rustc convention; `compute_non_text_layouts` filters __text
///    out so the first lookup misses).
pub(crate) fn resolve_local_nsect(
    sym: Sym,
    member_vaddr: u64,
    non_text_sections: &[NonTextSectionLayout],
    data_non_text_sections: &[DataSectionLayout],
) -> Option<u64> {
    let (n_type, n_sect, n_value) = (sym.n_type, sym.n_sect, sym.n_value);
    if (n_type & N_TYPE) != N_SECT || n_sect == 0 {
        return None;
    }
    if let Some(layout) = non_text_sections.iter().find(|s| s.section_index == n_sect) {
        // swap-2k: `n_value` is the sym's *object-file* address
        // (`section.addr + intra_offset`); multi-section staticlibs
        // like libtorajs_fmt.a place `__cstring` at section.addr =
        // 0x3814 (after `__text` + `__const`). Subtract `member_addr`
        // to recover the intra-section offset before adding the
        // final placement — mirrors the data_non_text_sections arm.
        Some(layout.final_vaddr + n_value.saturating_sub(layout.member_addr))
    } else if let Some(layout) = data_non_text_sections
        .iter()
        .find(|s| s.section_index == n_sect)
    {
        Some(layout.final_vaddr + n_value.saturating_sub(layout.member_addr))
    } else if n_sect == 1 {
        Some(member_vaddr + n_value)
    } else {
        None
    }
}

/// The final address of section `ordinal`'s first byte less its address
/// in the member: what turns a member address in it into a final one.
/// `member_vaddr` is where the member's `__text` lands.
pub(crate) fn section_slide(
    obj: &MemberObj<'_>,
    member_vaddr: u64,
    non_text_sections: &[NonTextSectionLayout],
    data_non_text_sections: &[DataSectionLayout],
    ordinal: u8,
) -> Option<u64> {
    let slide = |final_vaddr: u64, member_addr: u64| final_vaddr.wrapping_sub(member_addr);
    if let Some(s) = non_text_sections
        .iter()
        .find(|s| s.section_index == ordinal)
    {
        return Some(slide(s.final_vaddr, s.member_addr));
    }
    if let Some(s) = data_non_text_sections
        .iter()
        .find(|s| s.section_index == ordinal)
    {
        return Some(slide(s.final_vaddr, s.member_addr));
    }
    let text = obj.text_section()?;
    (text.section_index == ordinal).then(|| slide(member_vaddr, text.member_addr))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One nlist row with `n_type`, `n_sect`, `n_value`.
    fn row(n_type: u8, n_sect: u8, n_value: u64) -> Sym {
        Sym {
            n_strx: 0,
            n_type,
            n_sect,
            n_value,
        }
    }

    fn data_layout(section_index: u8, member_addr: u64, final_vaddr: u64) -> DataSectionLayout {
        DataSectionLayout {
            section_index,
            sectname: [0; 16],
            segname: [0; 16],
            member_internal_offset: 0,
            size: 0,
            flags: 0,
            has_file_storage: false,
            final_file_offset: 0,
            final_vaddr,
            member_addr,
            align: 0,
        }
    }

    /// A `__bss`-merged static (LLVM `__MergedGlobals`) at section 6,
    /// `n_value = section.addr = 0x23c8`, must resolve to the section's
    /// final vaddr with offset 0 — not `final_vaddr + 0x23c8`, which
    /// overshoots into `__LINKEDIT`. Regression for the swap-2f leaf
    /// fixture exit-1 (`UNHANDLED_REJECTION_OCCURRED` read garbage).
    #[test]
    fn data_section_subtracts_member_addr() {
        let sym = row(N_SECT, 6, 0x23c8);
        let layout = data_layout(6, 0x23c8, 0x1_0031_6264);
        let v = resolve_local_nsect(sym, 0xDEAD_BEEF, &[], &[layout]);
        assert_eq!(v, Some(0x1_0031_6264));
    }

    /// Intra-section offset is preserved: a symbol at
    /// `member_addr + 0x10` lands at `final_vaddr + 0x10`.
    #[test]
    fn data_section_preserves_intra_offset() {
        let sym = row(N_SECT, 4, 0x2408);
        let layout = data_layout(4, 0x2398, 0x2_0000_0000);
        let v = resolve_local_nsect(sym, 0xDEAD_BEEF, &[], &[layout]);
        assert_eq!(v, Some(0x2_0000_0070));
    }

    fn non_text_layout(
        section_index: u8,
        member_addr: u64,
        final_vaddr: u64,
    ) -> NonTextSectionLayout {
        NonTextSectionLayout {
            section_index,
            sectname: [0; 16],
            segname: [0; 16],
            member_internal_offset: 0,
            size: 0,
            final_file_offset: 0,
            final_vaddr,
            member_addr,
            align: 0,
        }
    }

    /// swap-2k regression — multi-section staticlib member (e.g.
    /// libtorajs_fmt.a packs `__text` + `__const` + `__cstring`)
    /// places `__cstring` at object-file `section.addr = 0x3814`.
    /// An LLVM `l_anon.*` sym pointing at b"-Infinity" within the
    /// section has `n_value = 0x3814 + intra_offset`. Without
    /// subtracting `member_addr` the resolver overshoots into the
    /// next member's `__text`, reading code bytes back as ASCII
    /// (fmt_dtoa returned `"2.3774616733207506"` instead of `"3.14"`).
    #[test]
    fn non_text_section_subtracts_member_addr() {
        let sym = row(N_SECT, 3, 0x3814 + 0x42);
        let layout = non_text_layout(3, 0x3814, 0x1_0009_C000);
        let v = resolve_local_nsect(sym, 0xDEAD_BEEF, &[layout], &[]);
        assert_eq!(v, Some(0x1_0009_C042));
    }

    /// Single-section member (member_addr=0) — the saturating_sub
    /// stays a no-op so legacy syscall/_malloc probes hold.
    #[test]
    fn non_text_section_zero_member_addr_is_no_op() {
        let sym = row(N_SECT, 2, 0x100);
        let layout = non_text_layout(2, 0, 0x1_0000_8000);
        let v = resolve_local_nsect(sym, 0xDEAD_BEEF, &[layout], &[]);
        assert_eq!(v, Some(0x1_0000_8100));
    }

    /// Non-`N_SECT` entries (e.g. undefined externs) return `None` so
    /// the caller falls through to the global sym-table lookup.
    #[test]
    fn non_nsect_returns_none() {
        let sym = row(0x00, 6, 0x23c8); // N_UNDF
        let layout = data_layout(6, 0x23c8, 0x1_0031_6264);
        let v = resolve_local_nsect(sym, 0xDEAD_BEEF, &[], &[layout]);
        assert_eq!(v, None);
    }
}
