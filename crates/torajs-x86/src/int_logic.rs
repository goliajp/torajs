//! Bitwise logic, shifts, bit scans and the flag-consuming `setcc` /
//! `cmovcc`.

use crate::insn::Insn;
use crate::int_arith::{group1, group1_i};
use crate::mem::{Mem, Op, Rm, encode, ext_r, op, rm, rr};
use crate::reg::{Cond, Gpr};

group1!("and", "AND", 4, "21", "23", "25",
    and_rr and_ri and_rm and_mr, and32_rr and32_ri and32_rm and32_mr);
group1!("or", "OR", 1, "09", "0B", "0D",
    or_rr or_ri or_rm or_mr, or32_rr or32_ri or32_rm or32_mr);
group1!("xor", "XOR", 6, "31", "33", "35",
    xor_rr xor_ri xor_rm xor_mr, xor32_rr xor32_ri xor32_rm xor32_mr);

/// `not dst`, 64-bit. `REX.W + F7 /2` NOT r/m64.
pub const fn not_r(dst: Gpr) -> Insn {
    ext_r(op(true, &[0xF7]), 2, dst).finish()
}

/// `not dst32`. `F7 /2` NOT r/m32.
pub const fn not32_r(dst: Gpr) -> Insn {
    ext_r(op(false, &[0xF7]), 2, dst).finish()
}

/// A shift by an immediate in group 2: `D1 /digit` for a count of 1,
/// one byte shorter, else `C1 /digit ib`.
const fn shift_i(digit: u8, w: bool, dst: Gpr, n: u8) -> Insn {
    debug_assert!(n < if w { 64 } else { 32 }, "shift count out of range");
    if n == 1 {
        ext_r(op(w, &[0xD1]), digit, dst).finish()
    } else {
        let mut b = ext_r(op(w, &[0xC1]), digit, dst);
        b.byte(n);
        b.finish()
    }
}

/// `D3 /digit`: a shift by cl.
const fn shift_cl(digit: u8, w: bool, dst: Gpr) -> Insn {
    ext_r(op(w, &[0xD3]), digit, dst).finish()
}

/// `shl dst, n`, 64-bit, `n < 64`. `REX.W + D1 /4` SHL r/m64, 1 for
/// `n == 1`, else `REX.W + C1 /4 ib` SHL r/m64, imm8.
pub const fn shl_ri(dst: Gpr, n: u8) -> Insn {
    shift_i(4, true, dst, n)
}

/// `shl dst32, n`, `n < 32`. `D1 /4` SHL r/m32, 1 for `n == 1`, else
/// `C1 /4 ib` SHL r/m32, imm8.
pub const fn shl32_ri(dst: Gpr, n: u8) -> Insn {
    shift_i(4, false, dst, n)
}

/// `shl dst, cl`, 64-bit. `REX.W + D3 /4` SHL r/m64, CL.
pub const fn shl_rcl(dst: Gpr) -> Insn {
    shift_cl(4, true, dst)
}

/// `shl dst32, cl`. `D3 /4` SHL r/m32, CL.
pub const fn shl32_rcl(dst: Gpr) -> Insn {
    shift_cl(4, false, dst)
}

/// `shr dst, n`, 64-bit, `n < 64`. `REX.W + D1 /5` SHR r/m64, 1 for
/// `n == 1`, else `REX.W + C1 /5 ib` SHR r/m64, imm8.
pub const fn shr_ri(dst: Gpr, n: u8) -> Insn {
    shift_i(5, true, dst, n)
}

/// `shr dst32, n`, `n < 32`. `D1 /5` SHR r/m32, 1 for `n == 1`, else
/// `C1 /5 ib` SHR r/m32, imm8.
pub const fn shr32_ri(dst: Gpr, n: u8) -> Insn {
    shift_i(5, false, dst, n)
}

/// `shr dst, cl`, 64-bit. `REX.W + D3 /5` SHR r/m64, CL.
pub const fn shr_rcl(dst: Gpr) -> Insn {
    shift_cl(5, true, dst)
}

/// `shr dst32, cl`. `D3 /5` SHR r/m32, CL.
pub const fn shr32_rcl(dst: Gpr) -> Insn {
    shift_cl(5, false, dst)
}

/// `sar dst, n`, 64-bit, `n < 64`. `REX.W + D1 /7` SAR r/m64, 1 for
/// `n == 1`, else `REX.W + C1 /7 ib` SAR r/m64, imm8.
pub const fn sar_ri(dst: Gpr, n: u8) -> Insn {
    shift_i(7, true, dst, n)
}

/// `sar dst32, n`, `n < 32`. `D1 /7` SAR r/m32, 1 for `n == 1`, else
/// `C1 /7 ib` SAR r/m32, imm8.
pub const fn sar32_ri(dst: Gpr, n: u8) -> Insn {
    shift_i(7, false, dst, n)
}

/// `sar dst, cl`, 64-bit. `REX.W + D3 /7` SAR r/m64, CL.
pub const fn sar_rcl(dst: Gpr) -> Insn {
    shift_cl(7, true, dst)
}

/// `sar dst32, cl`. `D3 /7` SAR r/m32, CL.
pub const fn sar32_rcl(dst: Gpr) -> Insn {
    shift_cl(7, false, dst)
}

/// `bsf dst, src`, 64-bit: the index of the lowest set bit. When `src`
/// is 0, ZF is set and `dst` is undefined (Intel SDM; current hardware
/// leaves it unchanged). `REX.W + 0F BC /r`
/// BSF r64, r/m64.
pub const fn bsf_rr(dst: Gpr, src: Gpr) -> Insn {
    rr(op(true, &[0x0F, 0xBC]), dst, src)
}

/// `bsf dst32, src32`. `0F BC /r` BSF r32, r/m32.
pub const fn bsf32_rr(dst: Gpr, src: Gpr) -> Insn {
    rr(op(false, &[0x0F, 0xBC]), dst, src)
}

/// `bsr dst, src`, 64-bit: the index of the highest set bit. When `src`
/// is 0, ZF is set and `dst` is undefined (Intel SDM; current hardware
/// leaves it unchanged). `REX.W + 0F BD /r`
/// BSR r64, r/m64.
pub const fn bsr_rr(dst: Gpr, src: Gpr) -> Insn {
    rr(op(true, &[0x0F, 0xBD]), dst, src)
}

/// `bsr dst32, src32`. `0F BD /r` BSR r32, r/m32.
pub const fn bsr32_rr(dst: Gpr, src: Gpr) -> Insn {
    rr(op(false, &[0x0F, 0xBD]), dst, src)
}

const fn popcnt(w: bool, dst: Gpr, src: Gpr) -> Insn {
    let op = Op {
        prefix: 0xF3,
        w,
        byte_rex: false,
        opcode: &[0x0F, 0xB8],
    };
    rr(op, dst, src)
}

/// `popcnt dst, src`, 64-bit; needs the POPCNT feature (x86-64-v2).
/// `F3 REX.W 0F B8 /r` POPCNT r64, r/m64.
pub const fn popcnt_rr(dst: Gpr, src: Gpr) -> Insn {
    popcnt(true, dst, src)
}

/// `popcnt dst32, src32`. `F3 0F B8 /r` POPCNT r32, r/m32.
pub const fn popcnt32_rr(dst: Gpr, src: Gpr) -> Insn {
    popcnt(false, dst, src)
}

/// `set<c> dst8`: the low byte of `dst` becomes 1 if `c` holds, else
/// 0; the other bytes are kept. `0F 90+cc /0` SETcc r/m8, with an empty
/// REX for spl / bpl / sil / dil.
pub const fn setcc8_r(c: Cond, dst: Gpr) -> Insn {
    let opcode = [0x0F, 0x90 | c.code()];
    let op = Op {
        prefix: 0,
        w: false,
        byte_rex: dst.byte_needs_rex(),
        opcode: &opcode,
    };
    ext_r(op, 0, dst).finish()
}

/// `cmov<c> dst, src`, 64-bit. `REX.W + 0F 40+cc /r` CMOVcc r64, r/m64.
pub const fn cmovcc_rr(c: Cond, dst: Gpr, src: Gpr) -> Insn {
    rr(op(true, &[0x0F, 0x40 | c.code()]), dst, src)
}

/// `cmov<c> dst32, src32`; `dst` is zero-extended even when `c` does
/// not hold. `0F 40+cc /r` CMOVcc r32, r/m32.
pub const fn cmovcc32_rr(c: Cond, dst: Gpr, src: Gpr) -> Insn {
    rr(op(false, &[0x0F, 0x40 | c.code()]), dst, src)
}

/// `cmov<c> dst, qword [m]`; the load happens whether or not `c`
/// holds. `REX.W + 0F 40+cc /r` CMOVcc r64, r/m64.
pub const fn cmovcc_rm(c: Cond, dst: Gpr, m: Mem) -> Insn {
    rm(op(true, &[0x0F, 0x40 | c.code()]), dst, m)
}

/// `cmov<c> dst32, dword [m]`. `0F 40+cc /r` CMOVcc r32, r/m32.
pub const fn cmovcc32_rm(c: Cond, dst: Gpr, m: Mem) -> Insn {
    rm(op(false, &[0x0F, 0x40 | c.code()]), dst, m)
}

const fn bt_i(w: bool, src: Gpr, bit: u8) -> Insn {
    debug_assert!(bit < if w { 64 } else { 32 }, "bit index out of range");
    let mut b = encode(op(w, &[0x0F, 0xBA]), 4, Rm::Reg(src.enc()));
    b.byte(bit);
    b.finish()
}

/// `bt src, bit`, 64-bit, `bit < 64`: CF becomes that bit of `src`.
/// `REX.W + 0F BA /4 ib` BT r/m64, imm8.
pub const fn bt_ri(src: Gpr, bit: u8) -> Insn {
    bt_i(true, src, bit)
}

/// `bt src32, bit`, `bit < 32`. `0F BA /4 ib` BT r/m32, imm8.
pub const fn bt32_ri(src: Gpr, bit: u8) -> Insn {
    bt_i(false, src, bit)
}

#[cfg(test)]
mod tests;
