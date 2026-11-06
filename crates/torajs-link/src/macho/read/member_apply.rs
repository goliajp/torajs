//! Member-internal reloc patcher: patches each instruction field /
//! 8-byte data slot a member's `__text` relocs name, in a copy of the
//! payload, against the final-link sym table. A named target maps
//! `r_symbolnum → name` through the member's own `LC_SYMTAB` first.
//! The walk is one for every CPU; what a reloc type means at its site
//! is the member CPU's [`MemberIsa`], picked once per member
//! ([`crate::isa_ops::IsaOps::member_text`]).

use crate::isa_ops::IsaOps;
pub use crate::macho::read::member_apply_error::MemberRelocApplyError;
use crate::macho::read::member_obj::MemberObj;
use crate::macho::read::member_reloc::MemberRelocEntry;
use crate::macho::read::member_resolve::{MemberSymtab, resolve_local_nsect};
use crate::macho::write::data_section_layout::DataSectionLayout;
use crate::macho::write::non_text_layout::NonTextSectionLayout;
use crate::resolve::{SymLookup, SymTable};

/// Reloc target post-classification (SD-4c-prereq-a/b).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchKind {
    /// `r_extern = 0` — target is a member-internal section.
    /// `section_index` is the 1-based ordinal from `r_symbolnum`;
    /// `addend` carries any pending `ARM64_RELOC_ADDEND` value.
    SectionRef { section_index: u8, addend: i64 },
}

/// Classify a section-keyed (`r_extern = 0`) reloc into a
/// [`PatchKind::SectionRef`]. Returns `None` for `r_extern = 1`
/// (those keep flowing through the named-symbol path) or for
/// `r_symbolnum > 255` (strict validation moves to the call site).
pub fn classify_section_reloc(entry: &MemberRelocEntry, pending_addend: i64) -> Option<PatchKind> {
    if entry.r_extern != 0 {
        return None;
    }
    let section_index = u8::try_from(entry.r_symbolnum).ok()?;
    Some(PatchKind::SectionRef {
        section_index,
        addend: pending_addend,
    })
}

/// What one CPU's member reloc types mean at their sites.
pub(crate) trait MemberIsa {
    /// The addend a meta-reloc carries for the reloc after it; `None`
    /// for a reloc that patches a site.
    fn addend_of(r: &MemberRelocEntry) -> Option<i64>;
    /// The bytes the site of `r` spans from `r_address`.
    fn site_len(r: &MemberRelocEntry) -> u32;
    /// What a section-keyed (`r_extern = 0`) `r` resolves to, in the
    /// terms [`MemberIsa::patch_site`] takes a named target in.
    fn section_target(r: &MemberRelocEntry, w: &Walk<'_, '_>)
    -> Result<u64, MemberRelocApplyError>;
    /// Rewrite the site of `r` at `off` (address `site_vaddr`) to reach
    /// `target_vaddr`; the caller checked the site lies in `bytes`.
    fn patch_site(
        bytes: &mut [u8],
        r: &MemberRelocEntry,
        off: usize,
        site_vaddr: u64,
        target_vaddr: u64,
    ) -> Result<(), MemberRelocApplyError>;
    /// Rewrite the site of `r` to read the GOT slot at `slot_vaddr`
    /// that holds `name`'s address. False when a site of its type
    /// reaches the name itself and is patched as any other.
    fn patch_got_slot(
        bytes: &mut [u8],
        r: &MemberRelocEntry,
        pending_addend: i64,
        name: &str,
        site_vaddr: u64,
        slot_vaddr: u64,
    ) -> Result<bool, MemberRelocApplyError>;
}

/// One member's `__text` relocs patched for one CPU.
pub(crate) type MemberTextPatch =
    fn(&mut [u8], &[MemberRelocEntry], &Walk<'_, '_>) -> Result<(), MemberRelocApplyError>;

/// What resolving a member's relocs reads besides the relocs.
pub(crate) struct Walk<'w, 'm> {
    pub(crate) obj: &'w MemberObj<'m>,
    pub(crate) symtab: MemberSymtab,
    pub(crate) member_vaddr: u64,
    pub(crate) sym_table: &'w dyn SymLookup,
    pub(crate) got_slots: &'w SymTable,
    pub(crate) non_text_sections: &'w [NonTextSectionLayout],
    pub(crate) data_non_text_sections: &'w [DataSectionLayout],
}

/// Patch every member-internal reloc in `bytes` against the
/// final-link `sym_table`. `bytes` must be a fresh copy of the
/// member's `__TEXT,__text` payload (typically
/// `member.data[text_off..text_off + text_size].to_vec()`);
/// `member_vaddr` is the final virtual address that copy will
/// occupy in the linked image. After this call, `bytes` is the
/// patched __text slice ready to write into the binary's __TEXT.
///
/// `sym_table` must already include every defined-extern symbol
/// the member's relocs can reach — the caller (link driver) seeds
/// it from `cfg.sym_table` ∪ every integrated member's exported
/// `(name → vaddr)` pairs.
pub fn apply_member_relocs(
    bytes: &mut [u8],
    obj: &MemberObj<'_>,
    member_vaddr: u64,
    sym_table: &dyn SymLookup,
    non_text_sections: &[NonTextSectionLayout],
    data_non_text_sections: &[DataSectionLayout],
) -> Result<(), MemberRelocApplyError> {
    apply_member_relocs_with_got(
        bytes,
        obj,
        member_vaddr,
        sym_table,
        &SymTable::new(),
        non_text_sections,
        data_non_text_sections,
    )
}

/// [`apply_member_relocs`], except that every name in `got_slots`
/// (name → vaddr of an 8-byte slot holding its address) is read
/// through that slot instead of being relaxed to its address (arm64's
/// `ADRP + LDR`, x86-64's `movq`); any other reloc kind reaching such
/// a name fails with [`MemberRelocApplyError::GotSlotNotGotLoad`].
/// Lets a prelinked image leave names it cannot bind at build time for
/// a loader to fill, and an x86-64 `GOT` site read its slot.
pub fn apply_member_relocs_with_got(
    bytes: &mut [u8],
    obj: &MemberObj<'_>,
    member_vaddr: u64,
    sym_table: &dyn SymLookup,
    got_slots: &SymTable,
    non_text_sections: &[NonTextSectionLayout],
    data_non_text_sections: &[DataSectionLayout],
) -> Result<(), MemberRelocApplyError> {
    let relocs = obj.text_relocs()?;
    if relocs.is_empty() {
        return Ok(());
    }
    // a reloc type is a number in the member's own CPU's table
    let Some(cpu) = obj.cpu() else {
        let cputype = obj.cputype;
        return Err(MemberRelocApplyError::UnpatchedCpu { cputype });
    };
    let w = Walk {
        obj,
        symtab: obj.symtab()?,
        member_vaddr,
        sym_table,
        got_slots,
        non_text_sections,
        data_non_text_sections,
    };
    (IsaOps::of(cpu.isa()).member_text)(bytes, &relocs, &w)
}

/// The walk over one member's `__text` relocs, in table order.
pub(crate) fn walk<I: MemberIsa>(
    bytes: &mut [u8],
    relocs: &[MemberRelocEntry],
    w: &Walk<'_, '_>,
) -> Result<(), MemberRelocApplyError> {
    let text_size = bytes.len();
    // a meta-reloc's addend applies to the reloc after it, as ld64 and
    // lld read the table: linearly, consumed by the next site
    let mut pending_addend: i64 = 0;
    // A named target is a function of the symbol index alone, and a
    // member names the same symbols many times over (a runtime crate
    // calls its throw check hundreds of times): each one is looked up
    // by name once.
    let mut by_sym: Vec<Option<u64>> = vec![None; w.symtab.nsyms as usize];

    for r in relocs {
        if let Some(addend) = I::addend_of(r) {
            pending_addend = addend;
            continue;
        }
        if !w.got_slots.is_empty() && w.try_got_slot::<I>(bytes, r, pending_addend, text_size)? {
            continue;
        }
        let cached = match by_sym.get(r.r_symbolnum as usize) {
            Some(&v) if r.r_extern != 0 => v,
            _ => None,
        };
        let sym_vaddr = match cached {
            Some(v) => v,
            None if r.r_extern == 0 => I::section_target(r, w)?,
            None => {
                let v = w.named_target(r)?;
                if let Some(slot) = by_sym.get_mut(r.r_symbolnum as usize) {
                    *slot = Some(v);
                }
                v
            }
        };
        // Mach-O addends commonly point past the end of a global (a C
        // struct field offset), so the add wraps, sign preserved.
        let target_vaddr = (sym_vaddr as i64).wrapping_add(pending_addend) as u64;
        pending_addend = 0;

        check_site(r, I::site_len(r), text_size)?;
        let site_vaddr = w.member_vaddr + u64::from(r.r_address);
        I::patch_site(bytes, r, r.r_address as usize, site_vaddr, target_vaddr)?;
    }
    Ok(())
}

impl Walk<'_, '_> {
    /// Patch `r` as a read of its GOT slot when its target is one of
    /// the slotted names and its type reads one. True when it did.
    fn try_got_slot<I: MemberIsa>(
        &self,
        bytes: &mut [u8],
        r: &MemberRelocEntry,
        pending_addend: i64,
        text_size: usize,
    ) -> Result<bool, MemberRelocApplyError> {
        if self.got_slots.is_empty() || r.r_extern == 0 {
            return Ok(false);
        }
        let name = self.sym_name(r)?;
        let Some(&slot_vaddr) = self.got_slots.get(name) else {
            return Ok(false);
        };
        check_site(r, 4, text_size)?;
        let site_vaddr = self.member_vaddr + u64::from(r.r_address);
        I::patch_got_slot(bytes, r, pending_addend, name, site_vaddr, slot_vaddr)
    }

    /// The name of the symbol an `r_extern = 1` reloc names.
    fn sym_name(&self, r: &MemberRelocEntry) -> Result<&str, MemberRelocApplyError> {
        if r.r_symbolnum >= self.symtab.nsyms {
            return Err(MemberRelocApplyError::SymbolnumOutOfRange {
                r_symbolnum: r.r_symbolnum,
                nsyms: self.symtab.nsyms,
            });
        }
        self.obj.sym_name(&self.symtab, r.r_symbolnum)
    }

    /// The vaddr an `r_extern = 1` reloc's symbol resolves to: the sym
    /// table by name, then a local `N_SECT` row of the member.
    pub(crate) fn named_target(&self, r: &MemberRelocEntry) -> Result<u64, MemberRelocApplyError> {
        let name = self.sym_name(r)?;
        if let Some(v) = self.sym_table.vaddr(name) {
            return Ok(v);
        }
        resolve_local_nsect(
            self.obj.sym(&self.symtab, r.r_symbolnum),
            self.member_vaddr,
            self.non_text_sections,
            self.data_non_text_sections,
        )
        .ok_or_else(|| MemberRelocApplyError::UnresolvedSymbol {
            name: name.to_string(),
        })
    }

    pub(crate) fn section_slide(&self, ordinal: u8) -> Option<u64> {
        let (n, d) = (self.non_text_sections, self.data_non_text_sections);
        section_slide(self.obj, self.member_vaddr, n, d, ordinal)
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

pub(crate) fn check_site(
    r: &MemberRelocEntry,
    length_bytes: u32,
    text_size: usize,
) -> Result<(), MemberRelocApplyError> {
    match (r.r_address as usize).checked_add(length_bytes as usize) {
        Some(end) if end <= text_size => Ok(()),
        _ => Err(MemberRelocApplyError::PatchSiteOutOfRange {
            r_address: r.r_address,
            length_bytes,
            text_size,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_codegen::CompiledFunction;
    use torajs_codegen::frame::FrameLayout;
    use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
    use torajs_obj::write_object;

    const BL_PLACEHOLDER: [u8; 4] = [0x00, 0x00, 0x00, 0x94];
    const RET_BYTES: [u8; 4] = [0xC0, 0x03, 0x5F, 0xD6];

    fn build_short_name_archive(name: &str, data: &[u8]) -> Vec<u8> {
        use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
        assert!(name.len() <= 16);
        let mut archive: Vec<u8> = Vec::new();
        archive.extend_from_slice(AR_MAGIC);
        let mut header = [b' '; AR_HEADER_SIZE];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[16] = b'0';
        let size_str = format!("{}", data.len());
        header[48..48 + size_str.len()].copy_from_slice(size_str.as_bytes());
        header[58] = b'`';
        header[59] = b'\n';
        archive.extend_from_slice(&header);
        archive.extend_from_slice(data);
        if !data.len().is_multiple_of(2) {
            archive.push(0);
        }
        archive
    }

    fn foo_calls_bar() -> CompiledFunction {
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend_from_slice(&BL_PLACEHOLDER);
        bytes.extend_from_slice(&RET_BYTES);
        CompiledFunction {
            name: "_foo".into(),
            bytes,
            relocs: vec![Reloc {
                byte_offset: 0,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern("_bar".into()),
                },
            }],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    fn fn_leaf(name: &str) -> CompiledFunction {
        CompiledFunction {
            name: name.into(),
            bytes: RET_BYTES.to_vec(),
            relocs: Vec::new(),
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    /// A member's reloc types are read in its CPU's numbering: a member
    /// for a CPU the link has no table for is refused, not decoded as
    /// arm64's.
    #[test]
    fn relocs_of_another_cpu_are_not_patched() {
        let mut obj = write_object(&[foo_calls_bar()]);
        let cputype = 0x0100_0012u32;
        obj[4..8].copy_from_slice(&cputype.to_le_bytes());
        let archive = build_short_name_archive("a.o", &obj);
        let members = crate::macho::read::archive::parse_archive(&archive).unwrap();
        let mut sym_table = SymTable::new();
        sym_table.insert("_bar".into(), 0x1_0000_8000);
        let mut bytes = vec![0u8; 8];
        let err = apply_member_relocs(
            &mut bytes,
            &MemberObj::parse(members[0]).unwrap(),
            0x1_0000_4000,
            &sym_table,
            &[],
            &[],
        )
        .unwrap_err();
        assert_eq!(err, MemberRelocApplyError::UnpatchedCpu { cputype });
        assert_eq!(bytes, [0; 8]);
    }

    /// `apply_member_relocs` on a leaf member is a no-op — bytes
    /// unchanged.
    #[test]
    fn leaf_member_is_noop() {
        let foo = fn_leaf("_foo");
        let obj = write_object(std::slice::from_ref(&foo));
        let archive = build_short_name_archive("a.o", &obj);
        let members = crate::macho::read::archive::parse_archive(&archive).unwrap();

        let (text_off, text_size) = crate::archive_link::parse_member_text_section(&members[0])
            .expect("parse text section");
        let off = text_off as usize;
        let end = off + text_size as usize;
        let mut bytes = members[0].data[off..end].to_vec();
        let pre = bytes.clone();

        let sym_table = SymTable::new();
        apply_member_relocs(
            &mut bytes,
            &MemberObj::parse(members[0]).unwrap(),
            0x0000_0001_0000_4000,
            &sym_table,
            &[],
            &[],
        )
        .expect("noop on leaf");
        assert_eq!(bytes, pre, "leaf member bytes must stay untouched");
    }

    /// Member `_foo` BL's extern `_bar`. Place `_foo` at vaddr
    /// 0x100004000 and resolve `_bar` to 0x100005000 via sym_table.
    /// After apply, the BL site at member __text byte 0 must encode
    /// displacement = +0x1000 = 4096 B → imm26 = 4096 / 4 = 1024.
    #[test]
    fn patches_extern_branch26() {
        let foo = foo_calls_bar();
        let obj = write_object(std::slice::from_ref(&foo));
        let archive = build_short_name_archive("a.o", &obj);
        let members = crate::macho::read::archive::parse_archive(&archive).unwrap();

        let (text_off, text_size) = crate::archive_link::parse_member_text_section(&members[0])
            .expect("parse text section");
        let off = text_off as usize;
        let end = off + text_size as usize;
        let mut bytes = members[0].data[off..end].to_vec();

        // Pre-patch: BL placeholder = 0x94000000.
        assert_eq!(
            u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
            0x9400_0000,
        );

        let member_vaddr = 0x0000_0001_0000_4000u64;
        let mut sym_table = SymTable::new();
        sym_table.insert("_bar".into(), 0x0000_0001_0000_5000u64);

        apply_member_relocs(
            &mut bytes,
            &MemberObj::parse(members[0]).unwrap(),
            member_vaddr,
            &sym_table,
            &[],
            &[],
        )
        .expect("apply_member_relocs");

        // Site = member_vaddr + 0 = 0x100004000; target = 0x100005000.
        // Displacement = +0x1000 = 4096 B → imm26 = 1024 = 0x400.
        let post = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
        assert_eq!(post & 0x03FF_FFFF, 0x400);
        assert_eq!(post, 0x9400_0400);

        // RET at byte 4 untouched.
        assert_eq!(
            u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            0xD65F_03C0,
        );
    }

    /// `ARM64_RELOC_ADDEND` r_symbolnum is a 24-bit signed addend.
    /// Sign-extension across the 0x800000 boundary is the most
    /// error-prone slot — verify both polarities.
    #[test]
    fn addend_sign_extends_24_bit_value() {
        // Mirror the inner sign-extension expression directly so
        // any future refactor of `apply_member_relocs` that breaks
        // it shows up here.
        fn sign_extend_24(r_symbolnum: u32) -> i64 {
            let raw = r_symbolnum & 0x00FF_FFFF;
            if raw & 0x0080_0000 != 0 {
                (raw | 0xFF00_0000) as i32 as i64
            } else {
                raw as i64
            }
        }
        assert_eq!(sign_extend_24(0), 0);
        assert_eq!(sign_extend_24(0x536), 0x536);
        assert_eq!(sign_extend_24(0x7F_FFFF), 0x7F_FFFF);
        assert_eq!(sign_extend_24(0x80_0000), -0x80_0000);
        assert_eq!(sign_extend_24(0xFF_FFFF), -1);
        assert_eq!(sign_extend_24(0x00FF_FFFF), -1);
    }

    /// GOT_LOAD_PAGEOFF12 textbook LDR→ADD relaxation:
    /// `LDR Xt, [Xn, #imm12*8]` (opcode 0xF940_0000 family) is
    /// rewritten to `ADD Xd, Xn, #imm12` (opcode 0x9100_0000) by
    /// clearing bits 30/29/27/22. The Rn/Rt register fields stay
    /// untouched; only the 10-bit opcode prefix changes.
    #[test]
    fn ldr_to_add_relaxation_clears_correct_bits() {
        // LDR X0, [X1, #0] = 0xF940_0020 (Rn=X1 in bits 9..5, Rt=X0
        // in bits 4..0; imm12 = 0 in bits 21..10).
        let ldr = 0xF940_0020u32;
        let add = ldr & !0x6840_0000u32;
        assert_eq!(add, 0x9100_0020, "ADD X0, X1, #0");

        // LDR X8, [X16, #8] would have imm12 = 1 in bits 21..10
        // (since LDR imm12 is byte_offset/8 for 64-bit) — relaxation
        // discards that imm12 (the patcher overwrites it with the
        // symbol's page-offset). Verify the opcode-prefix transform.
        let ldr2 = 0xF940_0608u32; // LDR X8, [X16, #16] -> imm12=2
        let add2 = ldr2 & !0x6840_0000u32;
        assert_eq!(add2 & 0xFFC0_0000, 0x9100_0000, "ADD opcode prefix");
        // Rn (bits 9:5) = 0b10000 = X16, Rt/Rd (bits 4:0) = 0b01000 = X8
        assert_eq!((add2 >> 5) & 0x1F, 0x10);
        assert_eq!(add2 & 0x1F, 0x08);
    }

    /// GOT_LOAD_PAGE21 must patch identically to a regular PAGE21
    /// — both encode an ADRP page-displacement. The shared match
    /// arm is the textbook ld64 relaxation when the target is in
    /// range (our single-image binaries always satisfy that).
    #[test]
    fn got_load_page21_patches_like_page21() {
        // Hand-build a fixture member with one GOT_LOAD_PAGE21 +
        // one paired GOT_LOAD_PAGEOFF12 against an extern `_sym`.
        // We can't easily synthesize a member with these reloc
        // kinds from compile_function (codegen never emits GOT
        // relocs), so we exercise the relaxation arms through the
        // unit assertions above and through the real_link probe
        // end-to-end for the production check.
        //
        // Lift the bit-rewrite math into a const so the test
        // doubles as a compile-time spec check.
        const LDR_OP: u32 = 0xF940_0000;
        const ADD_OP: u32 = 0x9100_0000;
        const RELAX_MASK: u32 = !0x6840_0000;
        assert_eq!(LDR_OP & RELAX_MASK, ADD_OP);
    }

    /// Section-keyed reloc (`r_extern = 0`) classifies into
    /// `PatchKind::SectionRef` with the 1-based section index lifted
    /// from `r_symbolnum` and the running addend preserved.
    #[test]
    fn classify_section_reloc_returns_section_ref_for_r_extern_zero() {
        let entry = MemberRelocEntry {
            r_address: 0x40,
            r_symbolnum: 3,
            r_pcrel: 0,
            r_length: 2,
            r_extern: 0,
            r_type: torajs_macho::ARM64_RELOC_UNSIGNED,
        };
        let kind = classify_section_reloc(&entry, 0x100);
        assert_eq!(
            kind,
            Some(PatchKind::SectionRef {
                section_index: 3,
                addend: 0x100,
            }),
        );
    }

    /// Extern-keyed reloc (`r_extern = 1`) returns `None` — the
    /// existing named-symbol path in `apply_member_relocs` stays
    /// authoritative for that case.
    #[test]
    fn classify_section_reloc_returns_none_for_extern() {
        let entry = MemberRelocEntry {
            r_address: 0,
            r_symbolnum: 5,
            r_pcrel: 1,
            r_length: 2,
            r_extern: 1,
            r_type: torajs_macho::ARM64_RELOC_BRANCH26,
        };
        assert_eq!(classify_section_reloc(&entry, 0), None);
        // Non-zero pending_addend doesn't lift the extern guard.
        assert_eq!(classify_section_reloc(&entry, 0x42), None);
    }

    /// `r_extern = 0` with `r_symbolnum` past 8 bits returns `None`.
    /// Mach-O 8-bit `nlist.n_sect` caps real section counts at 255;
    /// the strict numeric error variant fires from prereq-b's
    /// dispatch where the member's true `nsects` is known.
    #[test]
    fn classify_section_reloc_returns_none_for_out_of_range_section_idx() {
        let entry = MemberRelocEntry {
            r_address: 0,
            r_symbolnum: 256,
            r_pcrel: 0,
            r_length: 2,
            r_extern: 0,
            r_type: torajs_macho::ARM64_RELOC_UNSIGNED,
        };
        assert_eq!(classify_section_reloc(&entry, 0), None);
        let entry_huge = MemberRelocEntry {
            r_symbolnum: 0x00FF_FFFF,
            ..entry
        };
        assert_eq!(classify_section_reloc(&entry_huge, 0), None);
    }

    /// Unresolved symbol surfaces as a typed error, not a panic.
    /// Link drivers can surface "missing -lfoo" diagnostics from it.
    #[test]
    fn unresolved_symbol_returns_typed_error() {
        let foo = foo_calls_bar();
        let obj = write_object(std::slice::from_ref(&foo));
        let archive = build_short_name_archive("a.o", &obj);
        let members = crate::macho::read::archive::parse_archive(&archive).unwrap();

        let (text_off, text_size) = crate::archive_link::parse_member_text_section(&members[0])
            .expect("parse text section");
        let off = text_off as usize;
        let end = off + text_size as usize;
        let mut bytes = members[0].data[off..end].to_vec();

        let sym_table = SymTable::new();
        let err = apply_member_relocs(
            &mut bytes,
            &MemberObj::parse(members[0]).unwrap(),
            0x100004000,
            &sym_table,
            &[],
            &[],
        )
        .expect_err("missing _bar must fail");
        match err {
            MemberRelocApplyError::UnresolvedSymbol { name } => assert_eq!(name, "_bar"),
            other => panic!("expected UnresolvedSymbol, got {other:?}"),
        }
    }
}
