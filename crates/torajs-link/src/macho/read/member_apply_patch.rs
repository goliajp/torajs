//! What arm64's member `__text` reloc types mean at their sites: the
//! per-site instruction / slot rewrites, split out of `member_apply`
//! so the walk and the encodings stay in separate files.

use torajs_macho::{
    ARM64_RELOC_ADDEND, ARM64_RELOC_BRANCH26, ARM64_RELOC_GOT_LOAD_PAGE21,
    ARM64_RELOC_GOT_LOAD_PAGEOFF12, ARM64_RELOC_PAGE21, ARM64_RELOC_PAGEOFF12,
    ARM64_RELOC_SUBTRACTOR, ARM64_RELOC_TLVP_LOAD_PAGE21, ARM64_RELOC_TLVP_LOAD_PAGEOFF12,
    ARM64_RELOC_UNSIGNED,
};

use crate::isa_arm64::{
    patch_branch26, patch_page21, patch_pageoff12, read_u32_le, write_u32_le, write_unsigned64,
};
use crate::macho::read::dead_strip_rewrite_relocs::CutIsa;
use crate::macho::read::member_apply::{
    MemberIsa, MemberRelocApplyError, Walk, classify_section_reloc,
};
use crate::macho::read::member_reloc::MemberRelocEntry;

/// arm64's member relocs.
pub(crate) struct Arm64Member;

impl MemberIsa for Arm64Member {
    #[inline]
    fn addend_of(r: &MemberRelocEntry) -> Option<i64> {
        // a 24-bit signed value per <mach-o/arm64/reloc.h>
        (r.r_type == ARM64_RELOC_ADDEND).then(|| {
            let raw = r.r_symbolnum & 0x00FF_FFFF;
            if raw & 0x0080_0000 != 0 {
                (raw | 0xFF00_0000) as i32 as i64
            } else {
                raw as i64
            }
        })
    }

    #[inline]
    fn site_len(r: &MemberRelocEntry) -> u32 {
        if r.r_type == ARM64_RELOC_UNSIGNED {
            8
        } else {
            4
        }
    }

    /// The section's final base; the pending addend says where in it.
    fn section_target(
        r: &MemberRelocEntry,
        w: &Walk<'_, '_>,
    ) -> Result<u64, MemberRelocApplyError> {
        let Some(kind) = classify_section_reloc(r, 0) else {
            return Err(MemberRelocApplyError::InvalidSectionIndex {
                r_symbolnum: r.r_symbolnum,
                nsects: w.non_text_sections.len(),
            });
        };
        let crate::macho::read::member_apply::PatchKind::SectionRef { section_index, .. } = kind;
        let layout = (w.non_text_sections.iter())
            .find(|s| s.section_index == section_index)
            .ok_or(MemberRelocApplyError::SectionNotInMember { section_index })?;
        Ok(layout.final_vaddr)
    }

    #[inline]
    fn patch_site(
        bytes: &mut [u8],
        r: &MemberRelocEntry,
        off: usize,
        site_vaddr: u64,
        target_vaddr: u64,
    ) -> Result<(), MemberRelocApplyError> {
        patch_reloc_site(bytes, r, off, site_vaddr, target_vaddr)
    }

    #[inline]
    fn patch_got_slot(
        bytes: &mut [u8],
        r: &MemberRelocEntry,
        pending_addend: i64,
        name: &str,
        site_vaddr: u64,
        slot_vaddr: u64,
    ) -> Result<bool, MemberRelocApplyError> {
        patch_got_slot_site(bytes, r, pending_addend, name, site_vaddr, slot_vaddr).map(|()| true)
    }
}

impl CutIsa for Arm64Member {
    const SUBTRACTOR: u8 = ARM64_RELOC_SUBTRACTOR;

    /// A cut moves no pc-relative field of an arm64 member.
    #[inline]
    fn pcrel_bias(_: u8) -> Option<u64> {
        None
    }
}

/// Patch one reloc site in the member's `__text` copy — per-r_type
/// instruction-word / 8-byte-slot rewrite. The caller has already
/// bounds-checked `off + length_bytes <= bytes.len()`.
fn patch_reloc_site(
    bytes: &mut [u8],
    r: &MemberRelocEntry,
    off: usize,
    site_vaddr: u64,
    target_vaddr: u64,
) -> Result<(), MemberRelocApplyError> {
    match r.r_type {
        ARM64_RELOC_BRANCH26 => {
            let displacement = (target_vaddr as i64) - (site_vaddr as i64);
            let insn = read_u32_le(bytes, off);
            let patched = patch_branch26(insn, displacement).map_err(|_| {
                MemberRelocApplyError::BranchDisplacementOverflow {
                    site_vaddr,
                    target_vaddr,
                    displacement,
                }
            })?;
            write_u32_le(bytes, off, patched);
        }
        // GOT_LOAD_PAGE21 patches identically to PAGE21 — both
        // emit an ADRP that points at the target's page. The
        // ld64 "GOT optimization" replaces the GOT-indirected
        // pair with a direct PC-relative pair when the target
        // is inside the binary's ±4 GiB range, which our
        // single-image binaries always satisfy.
        //
        // TLVP_LOAD_PAGE21 likewise points its ADRP at the page of
        // the TLV descriptor itself, which is always in the image.
        ARM64_RELOC_PAGE21 | ARM64_RELOC_GOT_LOAD_PAGE21 | ARM64_RELOC_TLVP_LOAD_PAGE21 => {
            let target_page = (target_vaddr & !0xFFF) as i64;
            let site_page = (site_vaddr & !0xFFF) as i64;
            let displacement = target_page - site_page;
            let insn = read_u32_le(bytes, off);
            let patched = patch_page21(insn, displacement)
                .map_err(|_| page21_overflow(site_vaddr, target_vaddr, r))?;
            write_u32_le(bytes, off, patched);
        }
        // PAGEOFF12 patches the imm12 field (bits 21:10) of an
        // ADD or LDR instruction — the same bit slot regardless
        // of opcode, so a single patch covers both.
        ARM64_RELOC_PAGEOFF12 => {
            let offset12 = (target_vaddr & 0xFFF) as u32;
            let insn = read_u32_le(bytes, off);
            let patched =
                patch_pageoff12(insn, offset12).map_err(|_| misaligned(insn, target_vaddr, r))?;
            write_u32_le(bytes, off, patched);
        }
        // GOT_LOAD_PAGEOFF12 lives on an LDR instruction (load
        // the GOT slot, which itself holds the target's vaddr).
        // The textbook ld64 relaxation rewrites the LDR opcode
        // in place to an ADD opcode and then patches the imm12
        // with the symbol's own page-offset — turning
        // `ADRP+LDR (via GOT)` into `ADRP+ADD (direct)`. Bits
        // 30/29/27/22 differ between LDR (immediate, 64-bit
        // unsigned offset, 0xF940_0000 | …) and ADD (immediate,
        // 64-bit, shift=0, 0x9100_0000 | …); zeroing those
        // four bits in the instruction word performs the
        // rewrite without touching the Rn/Rt fields. Verified
        // bit-for-bit against ARMv8-A C6.2.184 + C6.2.4.
        //
        // TLVP_LOAD_PAGEOFF12's LDR reads a pointer to the TLV
        // descriptor (ld64's `__thread_ptrs` slot); the code after it
        // loads the descriptor's thunk from that pointer and calls it
        // with the descriptor in x0. The descriptor is always in the
        // image, so ld64 rewrites the LDR to the same ADD: x0 becomes
        // the descriptor's own address. Kept as an LDR on the
        // descriptor, x0 would hold the thunk and the call would jump
        // to the thunk's first instruction word read as an address.
        ARM64_RELOC_GOT_LOAD_PAGEOFF12 | ARM64_RELOC_TLVP_LOAD_PAGEOFF12 => {
            let insn_ldr = read_u32_le(bytes, off);
            // Hard error, not debug_assert: on a non-LDR encoding the
            // mask below fabricates a garbage instruction and ships it
            // with every gate green (see LoadRelaxNotLdr).
            if insn_ldr & 0xFFC0_0000 != 0xF940_0000 {
                return Err(MemberRelocApplyError::LoadRelaxNotLdr {
                    r_type: r.r_type,
                    insn: insn_ldr,
                    r_address: r.r_address,
                });
            }
            let insn_add = insn_ldr & !0x6840_0000;
            let offset12 = (target_vaddr & 0xFFF) as u32;
            let patched = patch_pageoff12(insn_add, offset12)
                .map_err(|_| misaligned(insn_add, target_vaddr, r))?;
            write_u32_le(bytes, off, patched);
        }
        ARM64_RELOC_UNSIGNED => {
            let slot: &mut [u8; 8] = (&mut bytes[off..off + 8])
                .try_into()
                .expect("PatchSiteOutOfRange guard already enforced 8-byte slot");
            write_unsigned64(slot, target_vaddr);
        }
        other => {
            return Err(MemberRelocApplyError::UnknownRelocType {
                r_type: other,
                r_address: r.r_address,
            });
        }
    }
    Ok(())
}

fn page21_overflow(
    site_vaddr: u64,
    target_vaddr: u64,
    r: &MemberRelocEntry,
) -> MemberRelocApplyError {
    MemberRelocApplyError::Page21Overflow {
        site_vaddr,
        target_vaddr,
        r_address: r.r_address,
    }
}

fn misaligned(insn: u32, target_vaddr: u64, r: &MemberRelocEntry) -> MemberRelocApplyError {
    MemberRelocApplyError::PageOff12Misaligned {
        insn,
        target_vaddr,
        r_address: r.r_address,
    }
}

/// Point a `GOT_LOAD_PAGE21` / `GOT_LOAD_PAGEOFF12` pair at the 8-byte
/// slot `slot_vaddr` and keep the `LDR`, so the code loads the target's
/// address from the slot at run time.
fn patch_got_slot_site(
    bytes: &mut [u8],
    r: &MemberRelocEntry,
    pending_addend: i64,
    name: &str,
    site_vaddr: u64,
    slot_vaddr: u64,
) -> Result<(), MemberRelocApplyError> {
    let off = r.r_address as usize;
    let insn = read_u32_le(bytes, off);
    let patched = match r.r_type {
        ARM64_RELOC_GOT_LOAD_PAGE21 if pending_addend == 0 => {
            let disp = (slot_vaddr & !0xFFF) as i64 - (site_vaddr & !0xFFF) as i64;
            patch_page21(insn, disp).map_err(|_| page21_overflow(site_vaddr, slot_vaddr, r))?
        }
        ARM64_RELOC_GOT_LOAD_PAGEOFF12 if pending_addend == 0 => {
            if insn & 0xFFC0_0000 != 0xF940_0000 {
                return Err(MemberRelocApplyError::LoadRelaxNotLdr {
                    r_type: r.r_type,
                    insn,
                    r_address: r.r_address,
                });
            }
            patch_pageoff12(insn, (slot_vaddr & 0xFFF) as u32)
                .map_err(|_| misaligned(insn, slot_vaddr, r))?
        }
        _ => {
            return Err(MemberRelocApplyError::GotSlotNotGotLoad {
                name: name.to_string(),
                r_type: r.r_type,
                r_address: r.r_address,
            });
        }
    };
    write_u32_le(bytes, off, patched);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reloc(r_type: u8) -> MemberRelocEntry {
        MemberRelocEntry {
            r_address: 0,
            r_symbolnum: 0,
            r_pcrel: 0,
            r_length: 2,
            r_extern: 1,
            r_type,
        }
    }

    fn patched(insn: u32, r_type: u8, target: u64) -> Result<u32, MemberRelocApplyError> {
        let mut bytes = insn.to_le_bytes();
        patch_reloc_site(&mut bytes, &reloc(r_type), 0, 0x1_0000_4000, target)?;
        Ok(u32::from_le_bytes(bytes))
    }

    /// `ldr x0, [x0, _tv@TLVPPAGEOFF]` becomes `add x0, x0, #off`: x0
    /// holds the descriptor's address for the `ldr x8, [x0]; blr x8`
    /// after it, not the thunk the descriptor stores.
    #[test]
    fn tlvp_pageoff12_ldr_becomes_add_of_the_descriptor() {
        let ldr_x0_x0 = 0xF940_0000;
        let add = patched(ldr_x0_x0, ARM64_RELOC_TLVP_LOAD_PAGEOFF12, 0x1_0000_8018).unwrap();
        assert_eq!(add, 0x9100_0000 | (0x018 << 10), "add x0, x0, #0x18");
    }

    #[test]
    fn tlvp_page21_points_at_the_descriptor_page() {
        let adrp_x0 = 0x9000_0000;
        let adrp = patched(adrp_x0, ARM64_RELOC_TLVP_LOAD_PAGE21, 0x1_0000_8018).unwrap();
        // four pages up: immlo = 0, immhi = 1
        assert_eq!(adrp, 0x9000_0000 | (1 << 5));
    }

    /// A member `bl` reaches the last word inside `± 128 MiB` and is
    /// refused a word past it, or off a word boundary, well inside
    /// the ±2 GiB an `i32` holds.
    #[test]
    fn a_branch26_past_its_reach_is_refused() {
        let site = 0x1_0000_4000u64;
        let bl = |d: i64| patched(0x9400_0000, ARM64_RELOC_BRANCH26, (site as i64 + d) as u64);
        assert_eq!(bl((1 << 27) - 4), Ok(0x9400_0000 | 0x01FF_FFFF));
        assert_eq!(bl(-(1 << 27)), Ok(0x9400_0000 | 0x0200_0000));
        for d in [1 << 27, -(1 << 27) - 4, 2] {
            assert_eq!(
                bl(d),
                Err(MemberRelocApplyError::BranchDisplacementOverflow {
                    site_vaddr: site,
                    target_vaddr: (site as i64 + d) as u64,
                    displacement: d,
                })
            );
        }
    }

    /// Every ADRP kind, and a GOT slot's ADRP, is refused a target page
    /// `4 GiB` away.
    #[test]
    fn a_page21_past_its_reach_is_refused() {
        let site = 0x1_0000_4000u64;
        let far = site + (1 << 32);
        for r_type in [
            ARM64_RELOC_PAGE21,
            ARM64_RELOC_GOT_LOAD_PAGE21,
            ARM64_RELOC_TLVP_LOAD_PAGE21,
        ] {
            assert!(patched(0x9000_0000, r_type, far - 0x1000).is_ok());
            assert_eq!(
                patched(0x9000_0000, r_type, far),
                Err(MemberRelocApplyError::Page21Overflow {
                    site_vaddr: site,
                    target_vaddr: far,
                    r_address: 0,
                })
            );
        }
        let mut bytes = 0x9000_0000u32.to_le_bytes();
        let r = reloc(ARM64_RELOC_GOT_LOAD_PAGE21);
        assert_eq!(
            patch_got_slot_site(&mut bytes, &r, 0, "_t", site, far),
            Err(MemberRelocApplyError::Page21Overflow {
                site_vaddr: site,
                target_vaddr: far,
                r_address: 0,
            })
        );
    }

    #[test]
    fn tlvp_pageoff12_on_another_encoding_is_refused() {
        let add_x0_x0 = 0x9100_0000;
        let err = patched(add_x0_x0, ARM64_RELOC_TLVP_LOAD_PAGEOFF12, 0x1_0000_8018);
        assert_eq!(
            err,
            Err(MemberRelocApplyError::LoadRelaxNotLdr {
                r_type: ARM64_RELOC_TLVP_LOAD_PAGEOFF12,
                insn: add_x0_x0,
                r_address: 0,
            })
        );
    }
}
