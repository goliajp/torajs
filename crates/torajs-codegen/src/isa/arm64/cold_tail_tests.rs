use super::*;
use crate::isa::arm64::enc::{b_cond_imm19, b_imm26, cond, movz_imm, nop};

fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect()
}

#[test]
fn an_empty_tail_adds_nothing() {
    let mut bytes = vec![0xAA; 12];
    assert!(ColdTail::new(true).place(&mut bytes, &mut Vec::new()));
    assert_eq!(bytes, vec![0xAA; 12]);
}

#[test]
fn off_builds_the_constant_in_place() {
    let mut tail = ColdTail::default();
    let mut bytes = Vec::new();
    tail.const_x(&mut bytes, Gpr::X12, 7);
    assert_eq!(words(&bytes), vec![movz_imm(Gpr::X12, 7, 0)]);
    assert!(tail.place(&mut bytes, &mut Vec::new()));
    assert_eq!(bytes.len(), 4);
}

/// One constant loaded twice shares a pool slot; the arm's entry and
/// exit branches meet the body offsets they were given.
#[test]
fn arms_and_loads_are_patched_after_the_body() {
    let mut tail = ColdTail::new(true);
    let mut bytes = Vec::new();
    tail.const_x(&mut bytes, Gpr::X12, 0x1122_3344_5566_7788);
    let entry = place(&mut bytes, Fix::Cond(cond::NE));
    tail.const_x(&mut bytes, Gpr::X13, 0x1122_3344_5566_7788);
    let back = bytes.len();
    tail.arm(vec![entry], back, |code, _| write_u32(code, nop()));
    write_u32(&mut bytes, nop());
    assert!(tail.place(&mut bytes, &mut Vec::new()));
    // body 0..16, arm 16..24, pool at 24
    assert_eq!(
        words(&bytes),
        vec![
            ldr_x_lit(Gpr::X12, 24),
            b_cond_imm19(cond::NE, 12),
            ldr_x_lit(Gpr::X13, 16),
            nop(),
            nop(),
            b_imm26(-8),
            0x5566_7788,
            0x1122_3344,
        ]
    );
}

#[test]
fn a_branch_out_of_reach_is_reported() {
    let mut tail = ColdTail::new(true);
    let mut bytes = Vec::new();
    let entry = place(&mut bytes, Fix::Cbz(Gpr::X0));
    bytes.resize(1 << 20, 0);
    tail.arm(vec![entry], 4, |code, _| write_u32(code, nop()));
    assert!(!tail.place(&mut bytes, &mut Vec::new()));
}

fn place(bytes: &mut Vec<u8>, fix: Fix) -> (usize, Fix) {
    crate::isa::arm64::rc_dec::place(bytes, fix)
}
