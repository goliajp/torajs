//! The aarch64 half of the link: instruction-word patchers for the
//! relocations the user functions carry, the instruction words the
//! link writes itself (dyld stubs, an elided site's replacement, the
//! answer-0 stub) and the function alignment of `__text`. A member
//! object's `ARM64_RELOC_*` patching, the GOT load relaxation among
//! it, still reads instruction bits in `macho/read/member_apply_patch`.
//!
//! Encoding references:
//!
//! - `BL` / `B` — ARMv8-A ARM C6.2.36 / C6.2.37. Bits 25..0 hold a
//!   signed 26-bit immediate; the branch target is
//!   `site + (sign_extend(imm26) << 2)`.
//! - `ADRP` — ARMv8-A ARM C6.2.10. The 21-bit immediate is split:
//!   bits 30..29 carry `immlo` (low 2 bits) and bits 23..5 carry
//!   `immhi` (high 19 bits). The target is
//!   `(site & ~0xFFF) + (sign_extend(imm21) << 12)`.
//! - `ADD (immediate)` — ARMv8-A ARM C6.2.4. Bits 21..10 carry the
//!   12-bit immediate.
//! - `ARM64_RELOC_UNSIGNED` — 8-byte little-endian absolute address.
//!
//! Each patcher takes the unpatched instruction word (with the
//! immediate bits **already cleared to 0** by the codegen — that's
//! how `torajs_codegen` emits ADRP/ADD reloc sites) and returns
//! the patched word. A user function's `BL` / `B` site is the one that
//! may carry an addend: its imm26 holds it in words, and the branch
//! goes to `S + A` ([`branch26_addend`]), as `R_AARCH64_CALL26` reads.

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::RelocKind;

mod elide;

pub(crate) use elide::{patch_call, patch_fn_addr};

/// Bit-mask covering bits 25..0 of an instruction — the `imm26`
/// slot of `B` and `BL`.
const BRANCH26_MASK: u32 = 0x03FF_FFFF;

/// Bit-mask covering bits 30..29 ∪ 23..5 of an instruction — the
/// composite (`immlo`, `immhi`) slot of `ADRP`.
const PAGE21_MASK: u32 = 0x60FF_FFE0;

/// Bit-mask covering bits 21..10 of an instruction — the `imm12`
/// slot of `ADD (immediate)`.
const PAGEOFF12_MASK: u32 = 0x003F_FC00;

/// Patch a `BL` / `B` instruction word with a signed PC-relative
/// branch displacement `target_addr - site_addr` (in bytes).
///
/// The displacement must be 4-byte aligned (every aarch64
/// instruction is 4 bytes) and must fit in a 26-bit signed value
/// times 4 — i.e. `± 128 MiB`. Anything else is an error in every
/// build profile: the field cannot hold it, and truncating would
/// emit a branch to somewhere else.
pub fn patch_branch26(insn: u32, displacement_bytes: i64) -> Result<u32, Branch26Unreachable> {
    if displacement_bytes % 4 != 0 || !(-(1 << 27)..(1 << 27)).contains(&displacement_bytes) {
        return Err(Branch26Unreachable {
            insn,
            displacement: displacement_bytes,
        });
    }
    let masked_imm26 = ((displacement_bytes / 4) as u32) & BRANCH26_MASK;
    Ok((insn & !BRANCH26_MASK) | masked_imm26)
}

/// A `BL` / `B` displacement (bytes) that is not a multiple of 4 or
/// lies outside `± 128 MiB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Branch26Unreachable {
    pub insn: u32,
    pub displacement: i64,
}

/// Patch an `ADRP` instruction word with a signed PC-relative
/// 4 KiB-page displacement (`(target & ~0xFFF) - (site & ~0xFFF)`,
/// in bytes — the patcher shifts internally).
///
/// `imm21 = page_displacement_bytes >> 12`, signed, fitting in
/// 21 bits — i.e. the target can reach `± 4 GiB` from the ADRP
/// site. A displacement off a page boundary or out of that range is
/// an error in every build profile.
pub fn patch_page21(insn: u32, page_displacement_bytes: i64) -> Result<u32, Page21Unreachable> {
    if page_displacement_bytes & 0xFFF != 0
        || !(-(1 << 32)..(1 << 32)).contains(&page_displacement_bytes)
    {
        return Err(Page21Unreachable {
            insn,
            page_displacement: page_displacement_bytes,
        });
    }
    let imm21_u = (page_displacement_bytes >> 12) as u32;
    let immlo = (imm21_u & 0b11) << 29;
    let immhi = ((imm21_u >> 2) & 0x7_FFFF) << 5;
    Ok((insn & !PAGE21_MASK) | immlo | immhi)
}

/// An `ADRP` page displacement (bytes) off a 4 KiB boundary or
/// outside `± 4 GiB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page21Unreachable {
    pub insn: u32,
    pub page_displacement: i64,
}

/// Patch the 12-bit `imm12` slot (bits 21:10) of an `ADD (immediate)`
/// or scaled load/store (LDR/STR, unsigned immediate) instruction with
/// the target's page-offset (`target_addr & 0xFFF`).
///
/// ADD and load/store share the same `imm12` bit slot but encode the
/// offset differently. ADD takes the raw byte offset. A load/store
/// stores the byte offset *divided by its access size* (the CPU
/// re-multiplies by the element width at execution). Writing the raw
/// byte offset into a scaled load therefore inflates the effective
/// displacement by the access size — e.g. a `ldr x` (8-byte) at +0x1F0
/// would dereference +0xF80. ld64 inspects the opcode and rescales;
/// this mirrors it (see [`load_store_scale`]).
///
/// Offsets ≥ 4096 (= 0x1000) trigger a debug-assert panic (every
/// caller masks the address with `& 0xFFF`). A load/store offset not
/// aligned to its access size is an error in every build profile: the
/// scaled immediate cannot express it, and encoding `offset >> scale`
/// would silently read or write the aligned word below the target.
pub fn patch_pageoff12(insn: u32, offset: u32) -> Result<u32, PageOff12Misaligned> {
    debug_assert!(
        offset < 0x1000,
        "PAGEOFF12 offset 0x{offset:X} must fit in 12 bits"
    );
    let scale = load_store_scale(insn);
    if offset & ((1 << scale) - 1) != 0 {
        return Err(PageOff12Misaligned {
            insn,
            offset,
            scale,
        });
    }
    let imm12 = ((offset >> scale) & 0xFFF) << 10;
    Ok((insn & !PAGEOFF12_MASK) | imm12)
}

/// A PAGEOFF12 target whose page offset is not a multiple of the
/// scaled load/store's access size (`1 << scale` bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageOff12Misaligned {
    pub insn: u32,
    pub offset: u32,
    pub scale: u32,
}

/// Access-size log2 (`scale`) of a load/store *unsigned immediate*
/// instruction, or `0` for any other opcode (ADD/SUB take the raw
/// offset).
///
/// The load/store unsigned-immediate family is identified by
/// `(insn & 0x3B00_0000) == 0x3900_0000`. The scale is the 2-bit
/// `size` field (bits 31:30) for integer and ≤64-bit SIMD&FP accesses;
/// 128-bit SIMD&FP (`V` bit 26 and `opc`-high bit 23 both set) is a
/// 16-byte access with scale 4. Matches cctools/ld64's ARM64
/// PAGEOFF12 rescaling.
fn load_store_scale(insn: u32) -> u32 {
    const LOAD_STORE_UIMM_MASK: u32 = 0x3B00_0000;
    const LOAD_STORE_UIMM_VAL: u32 = 0x3900_0000;
    if insn & LOAD_STORE_UIMM_MASK != LOAD_STORE_UIMM_VAL {
        return 0;
    }
    if insn & 0x0480_0000 == 0x0480_0000 {
        return 4;
    }
    insn >> 30
}

/// Write an 8-byte little-endian absolute address into a data
/// slot — the `ARM64_RELOC_UNSIGNED` resolution path. Used for
/// static function pointers and any place the
/// codegen emitted a zero-filled 8-byte hole expecting a fixup.
pub fn write_unsigned64(slot: &mut [u8; 8], target_addr: u64) {
    slot.copy_from_slice(&target_addr.to_le_bytes());
}

/// One Apple Silicon fetch line.
pub const TEXT_FN_ALIGN: u32 = 64;

/// The body of an answer-0 stub: `movz x0, #0` + `ret`.
pub const ANSWER_ZERO_STUB: [u8; 8] = [0x00, 0x00, 0x80, 0xD2, 0xC0, 0x03, 0x5F, 0xD6];

/// `nop`.
pub const NOP: u32 = 0xD503_201F;

/// Each `__TEXT,__stubs` entry is 12 bytes (three ARM64
/// instructions). Apple's textbook `ld64` lays out a 12-byte stub
/// for arm64 — matched here so `Section64.reserved2` and
/// `dyld_imports.len() * STUB_SIZE` line up with what `otool -hv`
/// expects.
pub const STUB_SIZE: u64 = 12;

/// Base encoding of `ADRP X16, #0`. Opcode bits 31..28 + Xd:
/// `0x90` (= `1_00_10000` ADRP family) at bit 31..24, plus
/// Xd = 16 at bits 4..0 → `0x9000_0010`. immlo (bits 30..29) and
/// immhi (bits 23..5) stay 0; `patch_page21` fills them.
pub(crate) const ADRP_X16_BASE: u32 = 0x9000_0010;

/// Base encoding of `LDR X16, [X16, #0]`. 64-bit LDR (immediate,
/// unsigned offset) opcode bits 31..22 = `0b11_111_001_01` =
/// `0xF94`, Rn=16 at bits 9..5 (`0x10 << 5 = 0x200`), Rt=16 at
/// bits 4..0 (`0x10`). imm12 (bits 21..10) stays 0;
/// `patch_pageoff12` recognises the 64-bit LDR and fills imm12 with
/// the byte page-offset scaled down to `slot_offset / 8`.
const LDR_X16_BASE: u32 = 0xF940_0210;

/// Fixed encoding of `BR X16`. ARMv8-A C6.2.36: branch top bits
/// `0xD61F` (bits 31..16), op2 (bits 15..10) = 0, Rn=16 (bits 9..5
/// = `0x10 << 5 = 0x200`), op3 / Rm (bits 4..0) = 0.
pub(crate) const BR_X16: u32 = 0xD61F_0200;

/// The three instruction words of the stub at `stub_vaddr` that
/// tail-calls through the lazy pointer at `slot_vaddr`.
pub(crate) fn stub_bytes(stub_vaddr: u64, slot_vaddr: u64) -> [u8; 12] {
    let slot_page = (slot_vaddr & !0xFFF) as i64;
    let stub_page = (stub_vaddr & !0xFFF) as i64;
    let page_disp = slot_page - stub_page;
    let pageoff_bytes = (slot_vaddr & 0xFFF) as u32;

    let adrp = patch_page21(ADRP_X16_BASE, page_disp).unwrap_or_else(|_| {
        panic!("la_ptr slot 0x{slot_vaddr:X} is out of ADRP reach of stub 0x{stub_vaddr:X}")
    });
    // patch_pageoff12 scales the byte offset by the 64-bit LDR's
    // access size internally — pass the raw page-offset, not the
    // pre-divided value.
    let ldr = patch_pageoff12(LDR_X16_BASE, pageoff_bytes).unwrap_or_else(|_| {
        panic!("la_ptr slot 0x{slot_vaddr:X} must be 8-byte aligned for the 64-bit LDR imm12")
    });

    let mut bytes = [0u8; 12];
    bytes[0..4].copy_from_slice(&adrp.to_le_bytes());
    bytes[4..8].copy_from_slice(&ldr.to_le_bytes());
    bytes[8..12].copy_from_slice(&BR_X16.to_le_bytes());
    bytes
}

/// Patch the instruction word (or data slot) at `byte_offset` of a
/// function placed at `fn_vaddr` so it reaches `target_vaddr`.
pub(crate) fn patch_reloc_site(
    bytes: &mut [u8],
    byte_offset: u32,
    fn_vaddr: u64,
    kind: &RelocKind,
    target_vaddr: u64,
) {
    let off = byte_offset as usize;
    let site_vaddr = fn_vaddr + u64::from(byte_offset);

    match kind {
        RelocKind::CallSite { .. } => {
            let insn = read_u32_le(bytes, off);
            let displacement =
                (target_vaddr as i64) - (site_vaddr as i64) + i64::from(branch26_addend(insn));
            let patched = patch_branch26(insn, displacement).unwrap_or_else(|_| {
                panic!(
                    "BRANCH26 displacement {displacement} from 0x{site_vaddr:X} to 0x{target_vaddr:X} is out of reach"
                )
            });
            write_u32_le(bytes, off, patched);
        }
        RelocKind::Page21 { .. } => {
            let target_page = (target_vaddr & !0xFFF) as i64;
            let site_page = (site_vaddr & !0xFFF) as i64;
            let displacement = target_page - site_page;
            let insn = read_u32_le(bytes, off);
            let patched = patch_page21(insn, displacement).unwrap_or_else(|_| {
                panic!("PAGE21 target 0x{target_vaddr:X} is out of ADRP reach of 0x{site_vaddr:X}")
            });
            write_u32_le(bytes, off, patched);
        }
        RelocKind::PageOff12 { .. } => {
            let offset = (target_vaddr & 0xFFF) as u32;
            let insn = read_u32_le(bytes, off);
            let patched = patch_pageoff12(insn, offset).unwrap_or_else(|e| {
                panic!(
                    "PAGEOFF12 target 0x{target_vaddr:X} at 0x{site_vaddr:X} is not aligned to the {}-byte access of 0x{:08X}",
                    1u32 << e.scale,
                    e.insn
                )
            });
            write_u32_le(bytes, off, patched);
        }
        RelocKind::AbsPtr64 { .. } => {
            let slot: &mut [u8; 8] = (&mut bytes[off..off + 8])
                .try_into()
                .expect("AbsPtr64 needs an 8-byte data slot");
            write_unsigned64(slot, target_vaddr);
        }
        RelocKind::Pc32 { .. } => unreachable!("x86-64 relocation past isa_relocs::check_relocs"),
    }
}

/// The addend a `BL` / `B` word holds in its imm26, in bytes.
fn branch26_addend(insn: u32) -> i32 {
    (((insn & BRANCH26_MASK) << 6) as i32 >> 6) * 4
}

pub(crate) fn read_u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
}

pub(crate) fn write_u32_le(bytes: &mut [u8], off: usize, value: u32) {
    bytes[off..off + 4].copy_from_slice(&value.to_le_bytes());
}

/// The index of `f`'s relocation at `off` that `want` takes.
pub(crate) fn reloc_index(
    f: &CompiledFunction,
    off: u32,
    want: impl Fn(&RelocKind) -> bool,
    what: &str,
) -> Result<usize, String> {
    f.relocs
        .iter()
        .position(|r| r.byte_offset == off && want(&r.kind))
        .ok_or_else(|| format!("elidable site: {}+{off:#x} carries no {what} reloc", f.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- patch_branch26 ----

    /// A call site's imm26 is its addend: the branch goes that many
    /// words past the target, forward or back.
    #[test]
    fn a_call_site_branches_its_imm26_past_the_target() {
        let call = RelocKind::CallSite {
            target: crate::symbol::lt::CallTarget::Extern(crate::symbol::test_symbol("_t")),
        };
        let site = |imm26: u32| {
            let mut bytes = (0x9400_0000u32 | imm26).to_le_bytes().to_vec();
            patch_reloc_site(&mut bytes, 0, 0x1000, &call, 0x2000);
            read_u32_le(&bytes, 0) & BRANCH26_MASK
        };
        assert_eq!(site(0), 0x400);
        assert_eq!(site(5), 0x405);
        assert_eq!(site(BRANCH26_MASK), 0x3FF);
    }

    /// `BL #target` from site 0 to target 16: displacement = +16 B,
    /// imm26 = 4. The base `BL` opcode word with imm26 = 0 is
    /// 0x94000000.
    #[test]
    fn branch26_forward_4_inst() {
        let bl_base = 0x9400_0000;
        let patched = patch_branch26(bl_base, 16).unwrap();
        assert_eq!(patched, 0x9400_0004);
        // Sanity: bottom 26 bits = 4.
        assert_eq!(patched & 0x03FF_FFFF, 4);
    }

    /// Backwards branch: displacement = -16 B, imm26 = -4 =
    /// 0x03FFFFFC in two's complement (26 bits).
    #[test]
    fn branch26_backward_4_inst() {
        let bl_base = 0x9400_0000;
        let patched = patch_branch26(bl_base, -16).unwrap();
        // imm26 = -4 in 26-bit two's complement = 0x03FFFFFC.
        assert_eq!(patched & 0x03FF_FFFF, 0x03FF_FFFC);
        // Top 6 bits stay = 0x94 >> 0 zeroed in low bits, top
        // unaffected.
        assert_eq!(patched >> 26, 0x94 >> 2);
    }

    #[test]
    fn branch26_zero_displacement_round_trip() {
        let bl_base = 0x9400_0000;
        assert_eq!(patch_branch26(bl_base, 0).unwrap(), bl_base);
    }

    /// Maximum positive displacement = (2^25 - 1) * 4 = 134217724 B
    /// → imm26 = 2^25 - 1 = 0x01FFFFFF.
    #[test]
    fn branch26_max_positive_displacement() {
        let bl_base = 0x9400_0000;
        let max_disp: i64 = ((1 << 25) - 1) * 4;
        let patched = patch_branch26(bl_base, max_disp).unwrap();
        assert_eq!(patched & 0x03FF_FFFF, 0x01FF_FFFF);
    }

    /// Maximum negative displacement = -(2^25) * 4 = -134217728 B
    /// → imm26 = -2^25 = 0x02000000 (26-bit two's complement).
    #[test]
    fn branch26_max_negative_displacement() {
        let bl_base = 0x9400_0000;
        let min_disp: i64 = -(1 << 25) * 4;
        let patched = patch_branch26(bl_base, min_disp).unwrap();
        assert_eq!(patched & 0x03FF_FFFF, 0x0200_0000);
    }

    /// Patching preserves the opcode (top 6 bits) of `B`
    /// (0x14000000) vs `BL` (0x94000000) — only the imm26 slot
    /// changes.
    #[test]
    fn branch26_preserves_opcode_bits() {
        let b_base = 0x1400_0000;
        let bl_base = 0x9400_0000;
        assert_eq!(patch_branch26(b_base, 16).unwrap() & !0x03FF_FFFF, b_base);
        assert_eq!(patch_branch26(bl_base, 16).unwrap() & !0x03FF_FFFF, bl_base);
    }

    /// An unaligned displacement and one a word past either end of
    /// `± 128 MiB` are refused in every build profile.
    #[test]
    fn branch26_refuses_what_its_field_cannot_hold() {
        let refused = |d: i64| {
            patch_branch26(0x9400_0000, d)
                == Err(Branch26Unreachable {
                    insn: 0x9400_0000,
                    displacement: d,
                })
        };
        assert!(refused(5));
        assert!(refused(-2));
        assert!(refused(1 << 27));
        assert!(refused(-(1 << 27) - 4));
        assert!(refused(1 << 31));
        assert!(refused(i64::MIN));
    }

    /// A user fn's `BL` whose distance to its target fits while the
    /// distance plus the addend it carries does not: the sum is what
    /// the branch must reach.
    #[test]
    #[should_panic(expected = "out of reach")]
    fn a_call_site_whose_addend_carries_it_out_of_reach_panics() {
        let call = RelocKind::CallSite {
            target: crate::symbol::lt::CallTarget::Extern(crate::symbol::test_symbol("_t")),
        };
        let mut bytes = (0x9400_0000u32 | 4).to_le_bytes().to_vec();
        patch_reloc_site(&mut bytes, 0, 0, &call, (1 << 27) - 4);
    }

    /// The other way round: the distance alone is a word past the
    /// field and a negative addend brings the branch back in reach.
    #[test]
    fn a_call_site_whose_addend_brings_it_back_in_reach_patches() {
        let call = RelocKind::CallSite {
            target: crate::symbol::lt::CallTarget::Extern(crate::symbol::test_symbol("_t")),
        };
        let mut bytes = (0x9400_0000u32 | BRANCH26_MASK).to_le_bytes().to_vec();
        patch_reloc_site(&mut bytes, 0, 0, &call, 1 << 27);
        assert_eq!(read_u32_le(&bytes, 0), 0x9400_0000 | 0x01FF_FFFF);
    }

    #[test]
    #[should_panic(expected = "out of ADRP reach")]
    fn a_page21_site_out_of_reach_panics() {
        let page = RelocKind::Page21 {
            target_sym: crate::symbol::test_symbol("_t"),
        };
        let mut bytes = 0x9000_0000u32.to_le_bytes().to_vec();
        patch_reloc_site(&mut bytes, 0, 0x1000, &page, 0x1000 + (1 << 32));
    }

    #[test]
    #[should_panic(expected = "out of ADRP reach")]
    fn a_stub_whose_slot_is_out_of_reach_panics() {
        let _ = stub_bytes(0x1_0000_0000, 0x2_0000_0000);
    }

    // ---- patch_page21 ----

    /// ADRP target page = site page → imm21 = 0; word unchanged.
    /// Base `ADRP X0, #0` opcode = 0x90000000.
    #[test]
    fn page21_zero_displacement_round_trip() {
        let adrp_base = 0x9000_0000;
        assert_eq!(patch_page21(adrp_base, 0).unwrap(), adrp_base);
    }

    /// ADRP one page forward (`+0x1000`): imm21 = 1.
    /// imm21 = 0b00000_00000_00000_00001 — immlo = 0b01 (bit
    /// 30..29), immhi = 0 (bit 23..5).
    /// patched = base | (1 << 29) = 0x90000000 | 0x20000000 =
    ///           0x90000000 ∪ 0x20000000 → 0x60000000 cleared
    ///           portion + 0x20000000 = 0xB0000000.
    /// Sanity: opcode top-3 bits (bit 31..29) = `1 (op) | 0
    /// (immlo[1]) | 1 (immlo[0])` = 0b101.
    #[test]
    fn page21_one_page_forward() {
        let adrp_base = 0x9000_0000;
        let patched = patch_page21(adrp_base, 0x1000).unwrap();
        // immlo = 1 << 29 = 0x20000000
        // immhi = 0
        let expected = (adrp_base & !PAGE21_MASK) | 0x2000_0000;
        assert_eq!(patched, expected);
    }

    /// ADRP backward one page (`-0x1000`): imm21 = -1 → 21-bit
    /// two's complement = 0x1FFFFF. immlo = 0b11 (bit 30..29) =
    /// 0x60000000. immhi = 0b111_1111_1111_1111_1111 (19 ones)
    /// at bit 23..5 = 0x00FFFFE0.
    #[test]
    fn page21_one_page_backward() {
        let adrp_base = 0x9000_0000;
        let patched = patch_page21(adrp_base, -0x1000).unwrap();
        // Expected immlo = 0b11 << 29 = 0x60000000.
        // Expected immhi = 0x7FFFF << 5 = 0x00FFFFE0.
        let expected = (adrp_base & !PAGE21_MASK) | 0x6000_0000 | 0x00FF_FFE0;
        assert_eq!(patched, expected);
        // The full 21 immediate bits unpack back to -1.
        let immlo = (patched >> 29) & 0b11;
        let immhi = (patched >> 5) & 0x7_FFFF;
        let imm21 = (immhi << 2) | immlo;
        let sign_extended = ((imm21 as i32) << 11) >> 11;
        assert_eq!(sign_extended, -1);
    }

    /// ADRP forward to page 0x42000 from site page 0: imm21 =
    /// 0x42 = 66 = 0b00000_00000_00000_1000010.
    ///   immlo (bits 1..0 of imm21) = 0b10 = 2 → patched bit
    ///                                30..29 = 0b10.
    ///   immhi (bits 20..2 of imm21) = 0x42 >> 2 = 0x10.
    ///                              At bit 23..5 = 0x10 << 5 =
    ///                              0x200.
    #[test]
    fn page21_arbitrary_page_displacement() {
        let adrp_base = 0x9000_0000;
        let patched = patch_page21(adrp_base, 0x42000).unwrap();
        let expected = (adrp_base & !PAGE21_MASK) | (0b10 << 29) | (0x10 << 5);
        assert_eq!(patched, expected);
    }

    /// A displacement off a page boundary and one a page past either
    /// end of `± 4 GiB` are refused in every build profile; the last
    /// page inside it at each end is taken.
    #[test]
    fn page21_refuses_what_its_field_cannot_hold() {
        let refused = |d: i64| {
            patch_page21(0x9000_0000, d)
                == Err(Page21Unreachable {
                    insn: 0x9000_0000,
                    page_displacement: d,
                })
        };
        assert!(refused(0x800));
        assert!(refused(1 << 32));
        assert!(refused(-(1 << 32) - 0x1000));
        assert!(patch_page21(0x9000_0000, (1 << 32) - 0x1000).is_ok());
        assert!(patch_page21(0x9000_0000, -(1 << 32)).is_ok());
    }

    // ---- patch_pageoff12 ----

    /// ADD imm12 = 0: word unchanged.
    /// Base `ADD X0, X0, #0` opcode = 0x91000000.
    #[test]
    fn pageoff12_zero_round_trip() {
        let add_base = 0x9100_0000;
        assert_eq!(patch_pageoff12(add_base, 0).unwrap(), add_base);
    }

    /// ADD imm12 = 0x123 lands at bit 21..10 = 0x123 << 10 =
    /// 0x48C00.
    #[test]
    fn pageoff12_arbitrary_offset() {
        let add_base = 0x9100_0000;
        let patched = patch_pageoff12(add_base, 0x123).unwrap();
        let expected = (add_base & !PAGEOFF12_MASK) | (0x123 << 10);
        assert_eq!(patched, expected);
        // Round-trip extract:
        assert_eq!(((patched >> 10) & 0xFFF), 0x123);
    }

    /// ADD imm12 = 0xFFF (max 12-bit value).
    #[test]
    fn pageoff12_max_offset() {
        let add_base = 0x9100_0000;
        let patched = patch_pageoff12(add_base, 0xFFF).unwrap();
        assert_eq!((patched >> 10) & 0xFFF, 0xFFF);
        // Bit 22 (the `sh` shift bit) stays 0 — the patcher
        // touches imm12 only.
        assert_eq!((patched >> 22) & 1, 0);
    }

    /// Patching does not flip the `sh` shift bit (bit 22). The
    /// codegen pre-zeroes the imm12 slot but the ADD opcode shape
    /// must round-trip exactly.
    #[test]
    fn pageoff12_preserves_sh_bit() {
        // Force the sh bit on in the input — patcher must not
        // clear it.
        let add_with_sh = 0x9100_0000 | (1 << 22);
        let patched = patch_pageoff12(add_with_sh, 0x100).unwrap();
        assert_eq!((patched >> 22) & 1, 1, "sh bit must survive patching");
        assert_eq!((patched >> 10) & 0xFFF, 0x100);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "PAGEOFF12 offset")]
    fn pageoff12_overflow_panics() {
        let _ = patch_pageoff12(0x9100_0000, 0x1000).unwrap();
    }

    /// A 64-bit `LDR Xt, [Xn, #imm]` (scale 3) must store the byte
    /// offset divided by 8 in imm12. Regression for the
    /// `__torajs_main_exit_code` Mutex::unlock crash: offset 0x1F0 was
    /// being written raw, so the CPU re-scaled it to +0xF80 and
    /// dereferenced a NULL slot. `LDR X0, [X8]` base = 0xF9400000.
    #[test]
    fn pageoff12_scales_ldr64() {
        let ldr_x = 0xF940_0000;
        let patched = patch_pageoff12(ldr_x, 0x1F0).unwrap();
        // imm12 = 0x1F0 >> 3 = 0x3E.
        assert_eq!((patched >> 10) & 0xFFF, 0x3E);
        // Effective offset the CPU computes = imm12 << 3 = 0x1F0.
        assert_eq!(((patched >> 10) & 0xFFF) << 3, 0x1F0);
    }

    /// A 32-bit `LDR Wt, [Xn, #imm]` (scale 2) stores offset / 4.
    /// `LDR W0, [X0]` base = 0xB9400000.
    #[test]
    fn pageoff12_scales_ldr32() {
        let ldr_w = 0xB940_0000;
        let patched = patch_pageoff12(ldr_w, 0x40).unwrap();
        assert_eq!((patched >> 10) & 0xFFF, 0x10);
    }

    /// A byte `LDRB Wt, [Xn, #imm]` (scale 0) stores the raw offset,
    /// same as ADD. `LDRB W0, [X0]` base = 0x39400000.
    #[test]
    fn pageoff12_ldrb_unscaled() {
        let ldrb = 0x3940_0000;
        let patched = patch_pageoff12(ldrb, 0x1F0).unwrap();
        assert_eq!((patched >> 10) & 0xFFF, 0x1F0);
    }

    /// A 128-bit SIMD&FP `LDR Qt, [Xn, #imm]` (scale 4) stores
    /// offset / 16. `LDR Q0, [X0]` base = 0x3DC00000 (V=1, opc-high
    /// set, size=0).
    #[test]
    fn pageoff12_scales_ldr128() {
        let ldr_q = 0x3DC0_0000;
        let patched = patch_pageoff12(ldr_q, 0x100).unwrap();
        assert_eq!((patched >> 10) & 0xFFF, 0x10);
    }

    /// ADD is never treated as a scaled access even when its opcode
    /// bits happen to overlap — `load_store_scale` returns 0.
    #[test]
    fn pageoff12_add_unscaled() {
        assert_eq!(load_store_scale(0x9100_0000), 0);
        let add = 0x9100_0000;
        assert_eq!((patch_pageoff12(add, 0x1F0).unwrap() >> 10) & 0xFFF, 0x1F0);
    }

    /// A load/store offset not aligned to its access size is a
    /// mis-encode — every build profile must refuse it. `LDR X0` /
    /// `STR X0` need 8-aligned offsets; 0x1F4 is not. `STR W0` (scale
    /// 2) takes 0x1F4 but not 0x1F2; `LDRB` takes anything.
    #[test]
    fn pageoff12_misaligned_scaled_access_is_an_error() {
        assert_eq!(
            patch_pageoff12(0xF940_0000, 0x1F4),
            Err(PageOff12Misaligned {
                insn: 0xF940_0000,
                offset: 0x1F4,
                scale: 3,
            })
        );
        assert!(patch_pageoff12(0xF900_0000, 0x1F4).is_err());
        assert!(patch_pageoff12(0xB900_0000, 0x1F4).is_ok());
        assert!(patch_pageoff12(0xB900_0000, 0x1F2).is_err());
        assert!(patch_pageoff12(0x3940_0000, 0x1F3).is_ok());
        assert!(patch_pageoff12(0x9100_0000, 0x1F3).is_ok());
    }

    // ---- write_unsigned64 ----

    #[test]
    fn unsigned64_round_trip_zero() {
        let mut slot = [0xAA; 8];
        write_unsigned64(&mut slot, 0);
        assert_eq!(slot, [0u8; 8]);
    }

    #[test]
    fn unsigned64_round_trip_canonical() {
        let mut slot = [0; 8];
        write_unsigned64(&mut slot, 0x0123_4567_89AB_CDEF);
        // LE byte order.
        assert_eq!(slot, [0xEF, 0xCD, 0xAB, 0x89, 0x67, 0x45, 0x23, 0x01]);
    }

    #[test]
    fn unsigned64_round_trip_typical_text_segment_base() {
        // The standard MH_EXECUTE __TEXT vmaddr on darwin-arm64.
        let mut slot = [0; 8];
        write_unsigned64(&mut slot, 0x0000_0001_0000_0000);
        assert_eq!(slot, [0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]);
    }
}
