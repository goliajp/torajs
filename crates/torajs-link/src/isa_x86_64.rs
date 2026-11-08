//! The x86-64 half of the link: resolving the relocations x86-64 user
//! functions carry.
//!
//! A `call rel32` ([`RelocKind::CallSite`]) and a rip-relative operand
//! ([`RelocKind::Pc32`]) both leave a 32-bit field pre-filled with the
//! relocation's addend `A`, and the field becomes `S + A - P`, `S` the
//! target and `P` the field's own address: `R_X86_64_PLT32` and
//! `R_X86_64_PC32` (System V AMD64 psABI §4.4). A static link has no
//! PLT, so a call's `L` is its target. An [`RelocKind::AbsPtr64`] slot
//! takes the target's address whole, as on aarch64.

use torajs_codegen::CompiledFunction;
use torajs_codegen::reloc::RelocKind;

use crate::resolve::{NamedSlots, ResolvedFunction, SymLookup, apply_relocs_with};

/// [`crate::resolve::apply_relocs`] for x86-64 code.
///
/// # Panics
///
/// As [`crate::resolve::apply_relocs`] does, and on a `Page21` or
/// `PageOff12`, an AArch64 relocation, which every link entry rejects
/// up front ([`crate::isa_relocs::check_relocs`]).
pub(crate) fn apply_relocs(
    funcs: &[CompiledFunction],
    fn_vaddrs: &[u64],
    sym_table: &dyn SymLookup,
    slots: NamedSlots,
) -> Vec<ResolvedFunction> {
    apply_relocs_with(funcs, fn_vaddrs, sym_table, slots, patch_reloc_site)
}

/// Resolves a rel32 `field` whose own address is `place` against
/// `target`: it becomes `target + A - place`, `A` the addend it holds.
///
/// # Panics
///
/// Panics when the result does not fit in 32 signed bits: the target
/// lies out of the field's reach, and truncating would point the
/// instruction somewhere else.
pub fn patch_rel32(field: &mut [u8; 4], place: u64, target: u64) {
    *field = rel32(*field, place, target)
        .unwrap_or_else(|v| panic!("rel32 {v} at 0x{place:X} to 0x{target:X} overflows i32"));
}

/// The rel32 `field` (holding its addend `A`) at `place` resolved
/// against `target`: `target + A - place`, or that value when it does
/// not fit in 32 signed bits.
pub(crate) fn rel32(field: [u8; 4], place: u64, target: u64) -> Result<[u8; 4], i64> {
    let addend = i64::from(i32::from_le_bytes(field));
    let value = (target as i64)
        .wrapping_add(addend)
        .wrapping_sub(place as i64);
    i32::try_from(value)
        .map(i32::to_le_bytes)
        .map_err(|_| value)
}

/// A Mach-O import stub: `jmp *disp32(%rip)`, `ff 25` and the field,
/// as ld64 lays one out for x86-64.
pub(crate) const STUB_SIZE: u64 = 6;

/// Appends the stub at `stub_vaddr` that jumps through the 8-byte
/// slot at `slot_vaddr`.
pub(crate) fn write_stub(buf: &mut Vec<u8>, stub_vaddr: u64, slot_vaddr: u64) {
    let mut field = [0u8; 4];
    patch_rel32(&mut field, stub_vaddr + STUB_SIZE, slot_vaddr);
    buf.extend_from_slice(&[0xff, 0x25]);
    buf.extend_from_slice(&field);
}

/// Patch the field (or data slot) at `byte_offset` of a function placed
/// at `fn_vaddr` so it reaches `target_vaddr`.
pub(crate) fn patch_reloc_site(
    bytes: &mut [u8],
    byte_offset: u32,
    fn_vaddr: u64,
    kind: &RelocKind,
    target_vaddr: u64,
) {
    let off = byte_offset as usize;
    match kind {
        RelocKind::CallSite { .. } | RelocKind::Pc32 { .. } => {
            let field = (&mut bytes[off..off + 4])
                .try_into()
                .expect("a 4-byte field");
            patch_rel32(field, fn_vaddr + u64::from(byte_offset), target_vaddr);
        }
        RelocKind::AbsPtr64 { .. } => {
            bytes[off..off + 8].copy_from_slice(&target_vaddr.to_le_bytes());
        }
        RelocKind::Page21 { .. } | RelocKind::PageOff12 { .. } => {
            unreachable!("aarch64 relocation past isa_relocs::check_relocs: {kind:?}")
        }
    }
}

mod elide;
pub(crate) use elide::patch_x86_64;

#[cfg(test)]
mod tests;
