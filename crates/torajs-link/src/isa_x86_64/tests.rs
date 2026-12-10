use super::*;
use crate::resolve::SymTable;
use crate::symbol::lt::{CallTarget, Reloc};
use torajs_codegen::frame::FrameLayout;
use torajs_core::ssa::FuncId;

fn func(name: &str, bytes: &[u8], relocs: Vec<Reloc>) -> CompiledFunction {
    CompiledFunction {
        name: crate::symbol::test_function(name),
        bytes: bytes.to_vec(),
        relocs,
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

fn reloc(byte_offset: u32, kind: RelocKind) -> Reloc {
    Reloc { byte_offset, kind }
}

/// Where the instruction whose rel32 field sits at `place` and ends
/// it lands, read back the way the processor does.
fn lands(bytes: &[u8], at: usize, place: u64) -> u64 {
    let rel = i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    (place + 4).wrapping_add_signed(i64::from(rel))
}

#[test]
fn a_call_and_a_rip_relative_lea_reach_their_targets() {
    // f0: call f1; lea rdi, [rip + g]; ret -- f1 placed below f0
    let f0 = func(
        "f0",
        &[
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x48, 0x8D, 0x3D, 0xFC, 0xFF, 0xFF, 0xFF, 0xC3,
        ],
        vec![
            reloc(
                1,
                RelocKind::CallSite {
                    target: CallTarget::Func(FuncId(1)),
                },
            ),
            reloc(
                8,
                RelocKind::Pc32 {
                    target_sym: crate::symbol::test_symbol("g"),
                },
            ),
        ],
    );
    let f1 = func("f1", &[0xC3], Vec::new());
    let syms: SymTable = SymTable::test_addresses([("g", 0x60_0010)]);
    let out = apply_relocs(
        &[f0, f1],
        &[0x40_1000, 0x40_0000],
        &syms,
        NamedSlots::Defined,
    );
    let b = &out[0].bytes;
    assert_eq!(lands(b, 1, 0x40_1001), 0x40_0000);
    assert_eq!(lands(b, 8, 0x40_1008), 0x60_0010);
    // -0x1005 and 0x1FF004
    assert_eq!(
        b.as_slice(),
        [
            0xE8, 0xFB, 0xEF, 0xFF, 0xFF, 0x48, 0x8D, 0x3D, 0x04, 0xF0, 0x1F, 0x00, 0xC3
        ]
    );
    assert_eq!(out[1].bytes, [0xC3]);
}

#[test]
fn an_extern_call_resolves_through_the_symbol_table() {
    let f0 = func(
        "f0",
        &[0xE8, 0xFC, 0xFF, 0xFF, 0xFF],
        vec![reloc(
            1,
            RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol("fmod")),
            },
        )],
    );
    let syms: SymTable = SymTable::test_addresses([("fmod", 0x40_2000)]);
    let out = apply_relocs(&[f0], &[0x40_1000], &syms, NamedSlots::Defined);
    assert_eq!(lands(&out[0].bytes, 1, 0x40_1001), 0x40_2000);
}

#[test]
fn the_addend_in_the_field_carries_through() {
    // mov r15, [rip + g + 0x10]: the field holds 0x10 - 4
    let mut field = 0x0Ci32.to_le_bytes();
    patch_rel32(&mut field, 0x1003, 0x5000);
    assert_eq!(i32::from_le_bytes(field), 0x5000 + 0x0C - 0x1003);
    assert_eq!(lands(&field, 0, 0x1003), 0x5010);
}

#[test]
fn an_absolute_slot_takes_the_address_whole() {
    let mut bytes = [0u8; 8];
    let kind = RelocKind::AbsPtr64 {
        target_sym: crate::symbol::test_symbol("g"),
    };
    patch_reloc_site(&mut bytes, 0, 0x40_1000, &kind, 0x60_0010);
    assert_eq!(u64::from_le_bytes(bytes), 0x60_0010);
}

#[test]
#[should_panic(expected = "overflows i32")]
fn a_target_out_of_reach_is_refused() {
    let mut field = (-4i32).to_le_bytes();
    patch_rel32(&mut field, 0x1000, 0x1000 + (1 << 31) + 8);
}

#[test]
#[should_panic(expected = "overflows i32")]
fn a_target_out_of_reach_below_is_refused() {
    let mut field = (-4i32).to_le_bytes();
    patch_rel32(&mut field, 0x1_0000_0000, 0x1_0000_0000 - (1 << 31));
}

#[test]
fn the_rel32_extremes_are_in_reach() {
    let place = 0x1_0000_0000u64;
    let mut field = (-4i32).to_le_bytes();
    patch_rel32(&mut field, place, place + i32::MAX as u64 + 4);
    assert_eq!(i32::from_le_bytes(field), i32::MAX);
    let mut field = (-4i32).to_le_bytes();
    patch_rel32(&mut field, place, place - (1 << 31) + 4);
    assert_eq!(i32::from_le_bytes(field), i32::MIN);
}

#[test]
#[should_panic(expected = "aarch64 relocation past isa_relocs::check_relocs")]
fn an_aarch64_relocation_is_refused() {
    let mut bytes = [0u8; 4];
    let kind = RelocKind::Page21 {
        target_sym: crate::symbol::test_symbol("g"),
    };
    patch_reloc_site(&mut bytes, 0, 0, &kind, 0);
}
