//! Integer data-processing — moves, arithmetic, logic, shifts, compare.

use crate::isa::arm64::Enc;
use crate::reg::Gpr;

/// MOVZ Xd, #imm16, LSL #(hw*16) — move 16-bit immediate into Rd with
/// zeroes elsewhere. ARM ARM C6.2.187. `hw` is the LSL quadrant
/// (0..=3). Building a 64-bit constant needs up to 4 instructions
/// (MOVZ + 3 MOVKs).
pub fn movz_imm(rd: Gpr, imm16: u16, hw: u8) -> u32 {
    debug_assert!(hw < 4, "hw must be 0..=3");
    0xD280_0000 | ((hw as u32) << 21) | ((imm16 as u32) << 5) | rd.idx()
}

/// MOVN Xd, #imm16, LSL #(hw*16) — move the inverse of the shifted
/// 16-bit immediate: every other quadrant comes out all-ones. ARM
/// ARM C6.2.185.
pub fn movn_imm(rd: Gpr, imm16: u16, hw: u8) -> u32 {
    debug_assert!(hw < 4, "hw must be 0..=3");
    0x9280_0000 | ((hw as u32) << 21) | ((imm16 as u32) << 5) | rd.idx()
}

/// MOVK Xd, #imm16, LSL #(hw*16) — keep other bits, overwrite the
/// hw-quadrant. ARM ARM C6.2.186.
pub fn movk_imm(rd: Gpr, imm16: u16, hw: u8) -> u32 {
    debug_assert!(hw < 4, "hw must be 0..=3");
    0xF280_0000 | ((hw as u32) << 21) | ((imm16 as u32) << 5) | rd.idx()
}

/// ADD Xd, Xn, Xm, LSL #0. ARM ARM C6.2.4.
pub fn add_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0x8B00_0000 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// ADD Xd, Xn, Xm, LSL #sh — shifted-register add. ARM ARM C6.2.4.
/// One-instruction strength reduction for `mul by 2^sh + 1`
/// (3/5/9 → x + (x << 1/2/3)), keeping small-constant multiplies off
/// the 3-cycle multiplier (RFC 20260719-select-formation blade 4:
/// csel-formed parity chains put the odd-arm `3n+1` on the loop's
/// critical path, where mul latency is the whole regression).
pub fn add_reg_lsl(rd: Gpr, rn: Gpr, rm: Gpr, shift: u32) -> u32 {
    debug_assert!(shift < 64, "shift amount must fit in imm6");
    0x8B00_0000 | (rm.idx() << 16) | (shift << 10) | (rn.idx() << 5) | rd.idx()
}

/// ADD Xd, Xn, #imm12. ARM ARM C6.2.4. `imm12 < 4096`.
pub fn add_imm(rd: Gpr, rn: Gpr, imm12: u16) -> u32 {
    debug_assert!(imm12 < 4096, "imm12 must fit in 12 bits");
    0x9100_0000 | ((imm12 as u32) << 10) | (rn.idx() << 5) | rd.idx()
}

/// ADD Wd, Wn, #imm12 — 32-bit add; the result wraps at 2^32 and
/// zeroes the upper half of Xd. ARM ARM C6.2.4.
pub fn add_w_imm(rd: Gpr, rn: Gpr, imm12: u16) -> u32 {
    debug_assert!(imm12 < 4096, "imm12 must fit in 12 bits");
    0x1100_0000 | ((imm12 as u32) << 10) | (rn.idx() << 5) | rd.idx()
}

/// SUB Wd, Wn, #imm12 — 32-bit subtract; wraps at 2^32 and zeroes the
/// upper half of Xd. ARM ARM C6.2.376.
pub fn sub_w_imm(rd: Gpr, rn: Gpr, imm12: u16) -> u32 {
    debug_assert!(imm12 < 4096, "imm12 must fit in 12 bits");
    0x5100_0000 | ((imm12 as u32) << 10) | (rn.idx() << 5) | rd.idx()
}

/// CMP Wn, #imm12 — alias of SUBS WZR, Wn, #imm12. ARM ARM C6.2.61.
pub fn cmp_w_imm(rn: Gpr, imm12: u16) -> u32 {
    debug_assert!(imm12 < 4096, "imm12 must fit in 12 bits");
    0x7100_001F | ((imm12 as u32) << 10) | (rn.idx() << 5)
}

/// TST Xn, #bitmask — alias of ANDS XZR, Xn, #imm with the logical
/// immediate given as its raw (N, immr, imms) fields: a run of
/// `imms + 1` ones rotated right by `immr` (N = 1: 64-bit element).
/// ARM ARM C6.2.402.
pub fn tst_imm(rn: Gpr, n: u32, immr: u32, imms: u32) -> u32 {
    debug_assert!(n < 2 && immr < 64 && imms < 64);
    0xF200_001F | (n << 22) | (immr << 16) | (imms << 10) | (rn.idx() << 5)
}

/// ADD Xd, Xn, #imm12, LSL #12 — shifted-immediate form (sh=1),
/// adds `imm12 * 4096`. Pairs with the plain form for frame sizes
/// past imm12. ARM ARM C6.2.4.
pub fn add_imm_lsl12(rd: Gpr, rn: Gpr, imm12: u16) -> u32 {
    debug_assert!(imm12 < 4096, "imm12 must fit in 12 bits");
    0x9140_0000 | ((imm12 as u32) << 10) | (rn.idx() << 5) | rd.idx()
}

/// SUB Xd, Xn, Xm, LSL #0. ARM ARM C6.2.376.
pub fn sub_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0xCB00_0000 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// SUB Xd, Xn, Xm, LSL #shift. ARM ARM C6.2.376.
pub fn sub_reg_lsl(rd: Gpr, rn: Gpr, rm: Gpr, shift: u32) -> u32 {
    debug_assert!(shift < 64, "shift amount must fit in imm6");
    0xCB00_0000 | (rm.idx() << 16) | (shift << 10) | (rn.idx() << 5) | rd.idx()
}

/// SUB Xd, Xn, #imm12. ARM ARM C6.2.376.
pub fn sub_imm(rd: Gpr, rn: Gpr, imm12: u16) -> u32 {
    debug_assert!(imm12 < 4096, "imm12 must fit in 12 bits");
    0xD100_0000 | ((imm12 as u32) << 10) | (rn.idx() << 5) | rd.idx()
}

/// SUB Xd, Xn, #imm12, LSL #12 — shifted-immediate form (sh=1),
/// subtracts `imm12 * 4096`. ARM ARM C6.2.376.
pub fn sub_imm_lsl12(rd: Gpr, rn: Gpr, imm12: u16) -> u32 {
    debug_assert!(imm12 < 4096, "imm12 must fit in 12 bits");
    0xD140_0000 | ((imm12 as u32) << 10) | (rn.idx() << 5) | rd.idx()
}

/// SUBS Xd, Xn, #imm12 — subtract immediate, set NZCV (canned-loop
/// down-counter; `cmp_imm` is this with Rd = XZR). ARM ARM C6.2.385.
/// clang golden: `subs x8, x8, #8` = 0xF100_2108.
pub fn subs_imm(rd: Gpr, rn: Gpr, imm12: u16) -> u32 {
    debug_assert!(imm12 < 4096, "imm12 must fit in 12 bits");
    0xF100_0000 | ((imm12 as u32) << 10) | (rn.idx() << 5) | rd.idx()
}

/// MUL Xd, Xn, Xm — alias for MADD Xd, Xn, Xm, XZR. ARM ARM C6.2.222.
pub fn mul_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0x9B00_7C00 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// SDIV Xd, Xn, Xm — signed divide. ARM ARM C6.2.371. Trapless;
/// INT64_MIN / -1 → INT64_MIN; divide-by-zero → 0 (higher layers guard).
pub fn sdiv_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0x9AC0_0C00 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// UDIV Xd, Xn, Xm — unsigned divide. ARM ARM C6.2.432.
pub fn udiv_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0x9AC0_0800 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// MSUB Xd, Xn, Xm, Ra — Ra - (Xn * Xm). Used to compute SREM:
/// `rem = a - (a / b) * b` via SDIV then MSUB. ARM ARM C6.2.220.
pub fn msub_reg(rd: Gpr, rn: Gpr, rm: Gpr, ra: Gpr) -> u32 {
    0x9B00_8000 | (rm.idx() << 16) | (ra.idx() << 10) | (rn.idx() << 5) | rd.idx()
}

/// AND Xd, Xn, Xm — logical AND, shifted-register form. ARM ARM C6.2.13.
pub fn and_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0x8A00_0000 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// ORR Xd, Xn, Xm — logical OR. ARM ARM C6.2.232.
pub fn orr_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0xAA00_0000 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// EOR Xd, Xn, Xm — logical XOR. ARM ARM C6.2.91.
pub fn eor_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0xCA00_0000 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// LSLV Xd, Xn, Xm — variable LSL (shift count mod 64). ARM ARM C6.2.157.
pub fn lslv_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0x9AC0_2000 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// ASRV Xd, Xn, Xm — variable arithmetic shift right. ARM ARM C6.2.20.
pub fn asrv_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0x9AC0_2800 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// LSRV Xd, Xn, Xm — variable logical shift right. ARM ARM C6.2.161.
pub fn lsrv_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0x9AC0_2400 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

/// LSL Xd, Xn, #sh — alias of UBFM Xd, Xn, #((64-sh)%64), #(63-sh).
/// ARM ARM C6.2.155. clang: `lsl x0, x1, #3` = 0xD37D_F020.
pub fn lsl_imm(rd: Gpr, rn: Gpr, sh: u32) -> u32 {
    debug_assert!(sh < 64);
    let immr = (64 - sh) % 64;
    let imms = 63 - sh;
    0xD340_0000 | (immr << 16) | (imms << 10) | (rn.idx() << 5) | rd.idx()
}

/// LSR Xd, Xn, #sh — alias of UBFM Xd, Xn, #sh, #63. ARM ARM
/// C6.2.160. clang: `lsr x0, x1, #3` = 0xD343_FC20.
pub fn lsr_imm(rd: Gpr, rn: Gpr, sh: u32) -> u32 {
    debug_assert!(sh < 64);
    0xD340_FC00 | (sh << 16) | (rn.idx() << 5) | rd.idx()
}

/// ASR Xd, Xn, #sh — alias of SBFM Xd, Xn, #sh, #63. ARM ARM
/// C6.2.19. clang: `asr x0, x1, #3` = 0x9343_FC20.
pub fn asr_imm(rd: Gpr, rn: Gpr, sh: u32) -> u32 {
    debug_assert!(sh < 64);
    0x9340_FC00 | (sh << 16) | (rn.idx() << 5) | rd.idx()
}

/// CMP Xn, Xm — alias for SUBS XZR, Xn, Xm. Sets NZCV based on
/// `Xn - Xm`; result discarded. ARM ARM C6.2.49 / C6.2.377.
pub fn cmp_reg(rn: Gpr, rm: Gpr) -> u32 {
    0xEB00_0000 | (rm.idx() << 16) | (rn.idx() << 5) | 31
}

/// CMP Xn, #imm12 — alias for SUBS XZR, Xn, #imm12. Sets NZCV based
/// on `Xn - imm`; result discarded. ARM ARM C6.2.48 / C6.2.375.
/// Round 5 popcount branch/const attack — lets `icmp x, #small-const`
/// skip the `MOVZ scratch, #c` rematerialization per compare.
pub fn cmp_imm(rn: Gpr, imm12: u16) -> u32 {
    debug_assert!(imm12 < 4096, "imm12 must fit in 12 bits");
    0xF100_0000 | ((imm12 as u32) << 10) | (rn.idx() << 5) | 31
}

/// CMP Wn, Wm — 32-bit form, alias for SUBS WZR, Wn, Wm. Sets NZCV
/// based on `Wn - Wm` (low 32 bits only); high 32 ignored. Needed
/// for I32-typed ICmp where the source 64-bit register slot has
/// non-zero high bits (e.g. `Load(I32, hdr, 0)` 64-bit-loads a heap
/// header whose high 32 bits hold `type_tag + flags` — a 64-bit
/// cmp would inadvertently compare those into the verdict and
/// misroute the rc_dec walk vs. cycle-buffer branch).
/// sf=0 → 0x6B00_0000 base (vs. 64-bit 0xEB00_0000).
pub fn cmp_w_reg(rn: Gpr, rm: Gpr) -> u32 {
    0x6B00_0000 | (rm.idx() << 16) | (rn.idx() << 5) | 31
}

/// AND Xd, Xn, #1 — extract the low bit (ZExtBoolToI64 + Trunc-to-Bool).
/// ARM ARM C6.2.12 with bitmask encoding N=1, immr=0, imms=0.
pub fn and_imm_one(rd: Gpr, rn: Gpr) -> u32 {
    0x9240_0000 | (rn.idx() << 5) | rd.idx()
}

/// SXTW Xd, Wn — sign-extend the low 32 bits of Xn into Xd (alias
/// of SBFM Xd, Xn, #0, #31). ARM ARM C6.2.335. Base = 0x9340_7C00.
pub fn sxtw_x_w(rd: Gpr, rn: Gpr) -> u32 {
    0x9340_7C00 | (rn.idx() << 5) | rd.idx()
}

/// CMP Xn, Wm, SXTW — SUBS XZR, Xn, Wm, SXTW (extended register):
/// equal exactly when `Xn` is the sign extension of its low 32 bits,
/// i.e. fits in an i32. ARM ARM C6.2.61.
pub fn cmp_x_w_sxtw(rn: Gpr, rm: Gpr) -> u32 {
    0xEB20_0000 | (rm.idx() << 16) | (0b110 << 13) | (rn.idx() << 5) | 31
}

/// The (N, immr, imms) fields of `v` as an AArch64 logical immediate:
/// a 2/4/8/16/32/64-bit element, repeated to fill 64 bits, whose
/// bits are one contiguous run of ones rotated right by `immr`.
/// All-zero and all-one have no encoding. ARM ARM C6.2.12
/// (DecodeBitMasks, run backwards).
pub fn logical_imm(v: u64) -> Option<(u32, u32, u32)> {
    if v == 0 || v == !0 {
        return None;
    }
    let mut size = 64u32;
    while size > 2 {
        let half = size / 2;
        let mask = (1u64 << half) - 1;
        if v & mask != (v >> half) & mask {
            break;
        }
        size = half;
    }
    let mask = if size == 64 { !0 } else { (1u64 << size) - 1 };
    let elem = v & mask;
    let ones = elem.count_ones();
    let run = (1u64 << ones) - 1;
    let ror = |x: u64, r: u32| {
        if r == 0 {
            x
        } else {
            ((x >> r) | (x << (size - r))) & mask
        }
    };
    let r = (0..size).find(|&r| ror(elem, r) == run)?;
    let immr = (size - r) % size;
    let imms = (!(size * 2 - 1) & 0x3F) | (ones - 1);
    Some(((size == 64) as u32, immr, imms))
}

fn logical_imm_op(base: u32, rd: Gpr, rn: Gpr, (n, immr, imms): (u32, u32, u32)) -> u32 {
    base | (n << 22) | (immr << 16) | (imms << 10) | (rn.idx() << 5) | rd.idx()
}

/// AND Xd, Xn, #bitmask — fields from [`logical_imm`]. ARM ARM C6.2.12.
pub fn and_imm(rd: Gpr, rn: Gpr, f: (u32, u32, u32)) -> u32 {
    logical_imm_op(0x9200_0000, rd, rn, f)
}

/// ORR Xd, Xn, #bitmask — fields from [`logical_imm`]. ARM ARM C6.2.240.
pub fn orr_imm(rd: Gpr, rn: Gpr, f: (u32, u32, u32)) -> u32 {
    logical_imm_op(0xB200_0000, rd, rn, f)
}

/// EOR Xd, Xn, #bitmask — fields from [`logical_imm`]. ARM ARM C6.2.97.
pub fn eor_imm(rd: Gpr, rn: Gpr, f: (u32, u32, u32)) -> u32 {
    logical_imm_op(0xD200_0000, rd, rn, f)
}

/// MOV Wd, Wn — 32-bit move via `ORR Wd, WZR, Wn`. The W-form write
/// auto-clears the top 32 bits of Xd → textbook ZExtI32ToI64.
/// ARM ARM C6.2.231 (alias) / C6.2.232 (sf=0 ORR).
pub fn mov_w_reg(rd: Gpr, rm: Gpr) -> u32 {
    0x2A00_03E0 | (rm.idx() << 16) | rd.idx()
}

/// MOV Xd, Xn — 64-bit move via `ORR Xd, XZR, Xn`. ARM ARM C6.2.231
/// (sf=1 form). Used for PtrToInt / IntToPtr.
pub fn mov_x_reg(rd: Gpr, rm: Gpr) -> u32 {
    0xAA00_03E0 | (rm.idx() << 16) | rd.idx()
}

/// RBIT Xd, Xn — reverse the bit order. ARM ARM C6.2.235 (sf=1).
pub fn rbit_reg(rd: Gpr, rn: Gpr) -> u32 {
    0xDAC0_0000 | (rn.idx() << 5) | rd.idx()
}

/// CLZ Xd, Xn — count leading zero bits. ARM ARM C6.2.51 (sf=1).
pub fn clz_reg(rd: Gpr, rn: Gpr) -> u32 {
    0xDAC0_1000 | (rn.idx() << 5) | rd.idx()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movz_x0_one_matches_arm_arm() {
        assert_eq!(movz_imm(Gpr::X0, 1, 0), 0xD280_0020);
    }

    // add-shifted golden bytes cross-checked against clang -arch arm64
    // (objdump of `add x3,x1,x1,lsl #1` / `add x0,x2,x2,lsl #2` /
    // `add x5,x4,x4,lsl #3`).
    #[test]
    fn add_reg_lsl_matches_clang() {
        assert_eq!(add_reg_lsl(Gpr::X3, Gpr::X1, Gpr::X1, 1), 0x8B01_0423);
        assert_eq!(add_reg_lsl(Gpr::X0, Gpr::X2, Gpr::X2, 2), 0x8B02_0840);
        assert_eq!(add_reg_lsl(Gpr::X5, Gpr::X4, Gpr::X4, 3), 0x8B04_0C85);
    }

    #[test]
    fn movz_x9_one_matches_arm_arm() {
        assert_eq!(movz_imm(Gpr::X9, 1, 0), 0xD280_0029);
    }

    #[test]
    fn movz_x10_two_matches_arm_arm() {
        assert_eq!(movz_imm(Gpr::X10, 2, 0), 0xD280_004A);
    }

    #[test]
    fn movz_with_hw_shifts_into_quadrants() {
        // MOVZ x0, #0xABCD, LSL #16 — hw=01 (bit 21), imm16=0xABCD, Rd=0
        // Word: bits 23-20 = 1011 = B, not A — naive derivation hits A.
        assert_eq!(movz_imm(Gpr::X0, 0xABCD, 1), 0xD2B5_79A0);
    }

    #[test]
    fn movk_x0_one_matches_arm_arm() {
        assert_eq!(movk_imm(Gpr::X0, 1, 0), 0xF280_0020);
    }

    #[test]
    fn movn_matches_arm_arm() {
        // MOVN x0, #0 = `mov x0, #-1`; MOVN x9, #1, LSL #16
        assert_eq!(movn_imm(Gpr::X0, 0, 0), 0x9280_0000);
        assert_eq!(movn_imm(Gpr::X9, 1, 1), 0x92A0_0029);
    }

    #[test]
    fn add_reg_x0_x9_x10_matches_arm_arm() {
        assert_eq!(add_reg(Gpr::X0, Gpr::X9, Gpr::X10), 0x8B0A_0120);
    }

    #[test]
    fn sub_w_cmp_w_tst_match_assembler() {
        // `as -arch arm64`: sub w11, w10, #1 / sub w0, w5, #7 /
        // cmp w10, #1 / cmp w3, #4095 / tst x10, #0xffff00000000
        assert_eq!(sub_w_imm(Gpr::X11, Gpr::X10, 1), 0x5100_054B);
        assert_eq!(sub_w_imm(Gpr::X0, Gpr::X5, 7), 0x5100_1CA0);
        assert_eq!(cmp_w_imm(Gpr::X10, 1), 0x7100_055F);
        assert_eq!(cmp_w_imm(Gpr::X3, 4095), 0x713F_FC7F);
        assert_eq!(tst_imm(Gpr::X10, 1, 32, 15), 0xF260_3D5F);
    }

    #[test]
    fn add_w_imm_matches_assembler() {
        // `as -arch arm64`: add w10, w9, #1 / add w0, w0, #4095
        assert_eq!(add_w_imm(Gpr::X10, Gpr::X9, 1), 0x1100_052A);
        assert_eq!(add_w_imm(Gpr::X0, Gpr::X0, 4095), 0x113F_FC00);
    }

    #[test]
    fn add_imm_x0_x0_two_matches_arm_arm() {
        assert_eq!(add_imm(Gpr::X0, Gpr::X0, 2), 0x9100_0800);
    }

    #[test]
    fn sub_reg_x0_x1_x2_matches_arm_arm() {
        assert_eq!(sub_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0xCB02_0020);
    }

    #[test]
    fn sub_imm_x0_x0_one_matches_arm_arm() {
        assert_eq!(sub_imm(Gpr::X0, Gpr::X0, 1), 0xD100_0400);
    }

    #[test]
    fn mul_x0_x1_x2_matches_arm_arm() {
        assert_eq!(mul_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0x9B02_7C20);
    }

    #[test]
    fn sdiv_x0_x1_x2_matches_arm_arm() {
        assert_eq!(sdiv_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0x9AC2_0C20);
    }

    #[test]
    fn udiv_x0_x1_x2_matches_arm_arm() {
        assert_eq!(udiv_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0x9AC2_0820);
    }

    #[test]
    fn msub_x0_x9_x10_x1_matches_arm_arm() {
        assert_eq!(msub_reg(Gpr::X0, Gpr::X9, Gpr::X10, Gpr::X1), 0x9B0A_8520);
    }

    #[test]
    fn and_x0_x1_x2_matches_arm_arm() {
        assert_eq!(and_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0x8A02_0020);
    }

    #[test]
    fn orr_x0_x1_x2_matches_arm_arm() {
        assert_eq!(orr_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0xAA02_0020);
    }

    #[test]
    fn eor_x0_x1_x2_matches_arm_arm() {
        assert_eq!(eor_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0xCA02_0020);
    }

    /// Immediate-shift alias trio vs clang (`lsl/lsr/asr x0, x1, #3`
    /// and `lsl x5, x9, #1` assembled + objdump'd on this machine).
    #[test]
    fn imm_shift_aliases_match_clang() {
        assert_eq!(lsl_imm(Gpr::X0, Gpr::X1, 3), 0xD37D_F020);
        assert_eq!(lsr_imm(Gpr::X0, Gpr::X1, 3), 0xD343_FC20);
        assert_eq!(asr_imm(Gpr::X0, Gpr::X1, 3), 0x9343_FC20);
        assert_eq!(lsl_imm(Gpr::X5, Gpr::X9, 1), 0xD37F_F925);
        // sh = 0 degenerates to the UBFM #0,#63 move alias.
        assert_eq!(lsl_imm(Gpr::X0, Gpr::X1, 0), 0xD340_FC20);
    }

    #[test]
    fn lslv_x0_x1_x2_matches_arm_arm() {
        assert_eq!(lslv_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0x9AC2_2020);
    }

    #[test]
    fn asrv_x0_x1_x2_matches_arm_arm() {
        assert_eq!(asrv_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0x9AC2_2820);
    }

    #[test]
    fn lsrv_x0_x1_x2_matches_arm_arm() {
        assert_eq!(lsrv_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0x9AC2_2420);
    }

    #[test]
    fn cmp_x9_imm5_matches_arm_arm() {
        // CMP X9, #5 = SUBS XZR, X9, #5
        assert_eq!(cmp_imm(Gpr::X9, 5), 0xF100_153F);
    }

    #[test]
    fn subs_x8_x8_imm8_matches_clang() {
        // clang golden (2026-07-19): `subs x8, x8, #8` = 0xF100_2108
        // (RFC 20260719-ctpop-range-sum blade 1a down-counter).
        assert_eq!(subs_imm(Gpr::X8, Gpr::X8, 8), 0xF100_2108);
    }

    #[test]
    fn cmp_x9_x10_matches_arm_arm() {
        assert_eq!(cmp_reg(Gpr::X9, Gpr::X10), 0xEB0A_013F);
    }

    #[test]
    fn cmp_w9_w10_matches_arm_arm() {
        // CMP Wn, Wm = SUBS WZR, Wn, Wm. sf=0 form differs only in the
        // top sf bit cleared (0x6B vs 0xEB). Same Rn/Rm bit layout.
        assert_eq!(cmp_w_reg(Gpr::X9, Gpr::X10), 0x6B0A_013F);
    }

    #[test]
    fn cmp_x_w_sxtw_matches_the_runtime() {
        // otool of ___torajs_anyv_box_i64: cmp x1, w1, sxtw
        assert_eq!(cmp_x_w_sxtw(Gpr::X1, Gpr::X1), 0xEB21_C03F);
    }

    #[test]
    fn sxtw_x0_w1_matches_arm_arm() {
        // SBFM x0, x1, #0, #31 → 0x9340_7C00 | (1 << 5) | 0
        assert_eq!(sxtw_x_w(Gpr::X0, Gpr::X1), 0x9340_7C20);
        assert_eq!(sxtw_x_w(Gpr::X9, Gpr::X9), 0x9340_7D29);
    }

    #[test]
    fn logical_immediates_match_clang() {
        // clang -c: and x0, x1, #1 / #0xff / #0xffff000000000000 /
        // orr x0, x1, #0x5555555555555555 / eor x0, x1, #0x8000000000000000 /
        // and x0, x1, #0xfffffffffffffffe / and x0, x1, #0x0f0f0f0f0f0f0f0f
        let f = |v| logical_imm(v).unwrap();
        assert_eq!(and_imm(Gpr::X0, Gpr::X1, f(1)), 0x9240_0020);
        assert_eq!(and_imm(Gpr::X0, Gpr::X1, f(0xff)), 0x9240_1C20);
        assert_eq!(
            and_imm(Gpr::X0, Gpr::X1, f(0xffff_0000_0000_0000)),
            0x9250_3C20
        );
        assert_eq!(
            orr_imm(Gpr::X0, Gpr::X1, f(0x5555_5555_5555_5555)),
            0xB200_F020
        );
        assert_eq!(
            eor_imm(Gpr::X0, Gpr::X1, f(0x8000_0000_0000_0000)),
            0xD241_0020
        );
        assert_eq!(and_imm(Gpr::X0, Gpr::X1, f(!1)), 0x927F_F820);
        assert_eq!(
            and_imm(Gpr::X0, Gpr::X1, f(0x0f0f_0f0f_0f0f_0f0f)),
            0x9200_CC20
        );
        assert_eq!(logical_imm(0), None);
        assert_eq!(logical_imm(!0), None);
        assert_eq!(logical_imm(0b101), None);
    }

    #[test]
    fn and_imm_one_x0_x9_matches_clang() {
        assert_eq!(and_imm_one(Gpr::X0, Gpr::X9), 0x9240_0120);
    }

    #[test]
    fn mov_w_reg_w0_from_w9_matches_arm_arm() {
        assert_eq!(mov_w_reg(Gpr::X0, Gpr::X9), 0x2A09_03E0);
    }

    #[test]
    fn mov_x_reg_x0_from_x9_matches_arm_arm() {
        assert_eq!(mov_x_reg(Gpr::X0, Gpr::X9), 0xAA09_03E0);
    }
}
