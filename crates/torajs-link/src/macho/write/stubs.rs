//! `__TEXT,__stubs` per-symbol trampolines for dyld-imported
//! libSystem symbols — SD-2a.
//!
//! Each import gets a 12-byte ARM64 trampoline:
//!
//! ```text
//!   ADRP x16, <la_ptr_page>     ; load page address of slot
//!   LDR  x16, [x16, #pageoff]   ; deref slot → libSystem fn addr
//!   BR   x16                    ; tail-call dyld-bound target
//! ```
//!
//! The slots live in `__DATA,__la_symbol_ptr` (8 B per import,
//! zero-init at link time; dyld fills them at load time via
//! `LC_DYLD_CHAINED_FIXUPS` in SD-3). Until SD-3 wires the chained
//! fixup encoding, the slots stay zero and exec'ing a stub would
//! jump to address 0 — link itself is valid, the binary just isn't
//! runnable for dyld-imported symbols. SD-2a's scope is the link-
//! side substrate; SD-2b wires `stub_vaddrs` into
//! `effective_sym_table` so user-fn reloc sites resolve onto the
//! stub instead of the raw libSystem symbol.
//!
//! Encoding references (ARMv8-A ARM):
//!
//! - **ADRP** — C6.2.10. 21-bit PC-relative page displacement.
//!   Base word `0x9000_0010` = `ADRP X16, #0`; `patch_page21` fills
//!   the immediate.
//! - **LDR (immediate, unsigned offset, 64-bit)** — C6.2.183. Base
//!   word `0xF940_0210` = `LDR X16, [X16]`; the 12-bit immediate
//!   encodes `slot_offset / 8`, so `patch_pageoff12` receives the
//!   scaled value. The slot must be 8-byte aligned (the section
//!   builder enforces this with a `debug_assert`).
//! - **BR Xn** — C6.2.36. Indirect branch with no link. Encoding
//!   for `BR X16` is the fixed word `0xD61F_0200`.

use std::collections::BTreeMap;

use crate::isa_ops::IsaOps;

/// Each `__DATA,__la_symbol_ptr` slot is 8 bytes (one 64-bit
/// pointer; dyld writes the resolved fn address here at bind time).
pub const LA_PTR_SLOT_SIZE: u64 = 8;

/// Append one stub per import, in `dyld_imports` order (sorted by
/// name, so the bytes are reproducible), each `isa.stub_size` bytes
/// in the instruction set's encoding.
///
/// `stubs_section_vaddr` is the final image vaddr of the first
/// byte of `__TEXT,__stubs`. `la_ptr_section_vaddr` is the final
/// image vaddr of the first byte of `__DATA,__la_symbol_ptr`.
/// Per-stub vaddrs / slot vaddrs are derived from these bases:
///
/// ```text
///   stub_i_vaddr = stubs_section_vaddr + i * isa.stub_size
///   slot_i_vaddr = la_ptr_section_vaddr + i * LA_PTR_SLOT_SIZE
/// ```
///
/// Under AArch64 each stub's three instructions resolve to:
///
/// ```text
///   ADRP X16, page_of(slot_i_vaddr)
///       page_disp = (slot_i_vaddr & ~0xFFF) - (stub_i_vaddr & ~0xFFF)
///   LDR  X16, [X16, slot_i_vaddr & 0xFFF]
///   BR   X16
/// ```
///
/// and panic if `la_ptr_section_vaddr` is not 8-byte aligned — the
/// slot scale of `LDR (immediate, 64-bit unsigned offset)` requires
/// the byte offset to be a multiple of 8 (the encoded `imm12` is
/// `byte_offset / 8`). Under x86-64 a stub is `jmp *disp32(%rip)`.
pub(crate) fn write_stubs(
    buf: &mut Vec<u8>,
    dyld_imports: &BTreeMap<String, u8>,
    (stubs_section_vaddr, la_ptr_section_vaddr): (u64, u64),
    isa: &IsaOps,
) {
    for i in 0..dyld_imports.len() as u64 {
        let stub_vaddr = stubs_section_vaddr + i * isa.stub_size;
        let slot_vaddr = la_ptr_section_vaddr + i * LA_PTR_SLOT_SIZE;
        (isa.write_stub)(buf, stub_vaddr, slot_vaddr);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::isa_arm64::{ADRP_X16_BASE, BR_X16};
    use torajs_target::Isa;

    struct Stub {
        name: String,
        bytes: Vec<u8>,
    }

    /// The AArch64 stubs of `imports`, one per import, named.
    fn build_stubs(imports: &BTreeMap<String, u8>, stubs: u64, la: u64) -> Vec<Stub> {
        let mut buf = Vec::new();
        write_stubs(&mut buf, imports, (stubs, la), &IsaOps::of(Isa::Aarch64));
        let names = imports.keys().cloned();
        (names.zip(buf.chunks(12)))
            .map(|(name, b)| Stub {
                name,
                bytes: b.to_vec(),
            })
            .collect()
    }

    /// x86-64 stubs stride by six bytes, each field counted from its
    /// own stub's end to its own slot.
    #[test]
    fn x86_64_stubs_are_rip_relative_jumps() {
        let mut buf = Vec::new();
        let x86 = IsaOps::of(Isa::X86_64);
        let imports = imports_of(&["_a", "_b"]);
        write_stubs(&mut buf, &imports, (0x1_0000_4000, 0x1_0000_8000), &x86);
        assert_eq!(buf.len(), 12);
        for (i, s) in buf.chunks(6).enumerate() {
            let end = 0x1_0000_4006 + 6 * i as u64;
            let disp = (0x1_0000_8000 + 8 * i as u64 - end) as u32;
            assert_eq!(s[..2], [0xff, 0x25]);
            assert_eq!(s[2..], disp.to_le_bytes());
        }
    }

    /// Test helper — all imports default to libSystem (ordinal 1).
    /// The stub builder doesn't read the ordinal field, so a
    /// uniform value is enough for ADRP/LDR/BR encoding round-trips.
    fn imports_of(names: &[&str]) -> BTreeMap<String, u8> {
        names.iter().map(|s| ((*s).to_string(), 1u8)).collect()
    }

    /// Empty `dyld_imports` → empty stub vector. Matches the
    /// SD-1 "syscall path" where no libSystem symbols are
    /// referenced and the binary stays byte-identical.
    #[test]
    fn empty_imports_emits_no_stubs() {
        let stubs = build_stubs(&BTreeMap::new(), 0x1_0000_4000, 0x1_0000_8000);
        assert!(stubs.is_empty());
    }

    /// One import → one 12-byte stub carrying the import's name.
    #[test]
    fn single_import_emits_one_12_byte_stub() {
        let imports = imports_of(&["_malloc"]);
        let stubs = build_stubs(&imports, 0x1_0000_8000, 0x1_0001_0000);
        assert_eq!(stubs.len(), 1);
        assert_eq!(stubs[0].name, "_malloc");
        assert_eq!(stubs[0].bytes.len(), 12);
    }

    /// Two imports → 24 bytes total. `BTreeSet` iter order is
    /// sorted-by-name, so the output is reproducible regardless of
    /// insertion order.
    #[test]
    fn two_imports_emit_24_bytes_sorted_by_name() {
        let imports = imports_of(&["_z_last", "_a_first"]);
        let stubs = build_stubs(&imports, 0x1_0000_8000, 0x1_0001_0000);
        assert_eq!(stubs.len(), 2);
        assert_eq!(stubs[0].name, "_a_first");
        assert_eq!(stubs[1].name, "_z_last");
        let total: usize = stubs.iter().map(|s| s.bytes.len()).sum();
        assert_eq!(total, 24);
    }

    /// ADRP imm21 round-trip. Stubs at 0x100008000, slots at
    /// 0x100010000 → page displacement = 0x10000 - 0x8000 = 0x8000
    /// → imm21 = 0x8.
    #[test]
    fn adrp_page_displacement_round_trips() {
        let imports = imports_of(&["_x"]);
        let stubs = build_stubs(&imports, 0x1_0000_8000, 0x1_0001_0000);
        let adrp = u32::from_le_bytes(stubs[0].bytes[0..4].try_into().unwrap());
        // immlo at bits 30..29, immhi at bits 23..5; reconstruct
        // the 21-bit unsigned value.
        let immlo = (adrp >> 29) & 0b11;
        let immhi = (adrp >> 5) & 0x7_FFFF;
        let imm21 = (immhi << 2) | immlo;
        assert_eq!(imm21, 0x8);
    }

    /// LDR imm12 round-trip. Slot at 0x100010100 → pageoff 0x100
    /// → imm12 = 0x100 / 8 = 0x20.
    #[test]
    fn ldr_pageoff_round_trips() {
        let imports = imports_of(&["_x"]);
        let stubs = build_stubs(&imports, 0x1_0000_8000, 0x1_0001_0100);
        let ldr = u32::from_le_bytes(stubs[0].bytes[4..8].try_into().unwrap());
        let imm12 = (ldr >> 10) & 0xFFF;
        assert_eq!(imm12, 0x100 / 8);
    }

    /// The third instruction is the unmodified `BR X16` opcode.
    #[test]
    fn br_x16_is_third_instruction() {
        let imports = imports_of(&["_x"]);
        let stubs = build_stubs(&imports, 0x1_0000_8000, 0x1_0001_0000);
        let br = u32::from_le_bytes(stubs[0].bytes[8..12].try_into().unwrap());
        assert_eq!(br, BR_X16);
    }

    /// Stubs + slots in the same 4 KiB page → ADRP imm21 = 0
    /// (page displacement = 0) → emitted ADRP word stays at the
    /// base encoding.
    #[test]
    fn same_page_stubs_emit_zero_adrp_immediate() {
        let imports = imports_of(&["_x"]);
        let stubs = build_stubs(&imports, 0x1_0000_4000, 0x1_0000_4FF8);
        let adrp = u32::from_le_bytes(stubs[0].bytes[0..4].try_into().unwrap());
        assert_eq!(adrp, ADRP_X16_BASE);
    }

    /// Per-stub vaddr stride = `STUB_SIZE` (12). For two imports the
    /// second stub's ADRP must compute its page displacement against
    /// `stubs_section_vaddr + STUB_SIZE`, not the section base. The
    /// LDR imm12 must walk by `LA_PTR_SLOT_SIZE` (8) per import.
    #[test]
    fn second_stub_uses_stride_aware_vaddrs() {
        let imports = imports_of(&["_a", "_b"]);
        // Choose vaddrs so that stub[0] and slot[0] share the
        // same page, while stub[1]'s page differs from slot[1]'s
        // by exactly one — this isolates the stride math from
        // base-only addressing.
        //
        // stub[0] = 0x100004000, slot[0] = 0x100004008
        // stub[1] = 0x10000400C, slot[1] = 0x100004010
        // Both stubs land in page 0x100004000, both slots too →
        // page displacement = 0 for both, but LDR pageoff differs:
        //   stub[0] LDR pageoff = 0x008 → imm12 = 1
        //   stub[1] LDR pageoff = 0x010 → imm12 = 2
        let stubs = build_stubs(&imports, 0x1_0000_4000, 0x1_0000_4008);
        let ldr0 = u32::from_le_bytes(stubs[0].bytes[4..8].try_into().unwrap());
        let ldr1 = u32::from_le_bytes(stubs[1].bytes[4..8].try_into().unwrap());
        assert_eq!((ldr0 >> 10) & 0xFFF, 1, "stub[0] imm12");
        assert_eq!((ldr1 >> 10) & 0xFFF, 2, "stub[1] imm12");
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "must be 8-byte aligned")]
    fn unaligned_la_ptr_section_panics() {
        let imports = imports_of(&["_x"]);
        // slot pageoff = 0x004 → not divisible by 8.
        let _ = build_stubs(&imports, 0x1_0000_8000, 0x1_0001_0004);
    }
}
