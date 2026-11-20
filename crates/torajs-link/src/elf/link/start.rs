//! `_start` of a static AArch64 Linux executable: the kernel enters it
//! with `argc` at `sp`, `argv` right after, `envp` after argv's null,
//! the auxiliary vector after envp's, and no thread pointer. It keeps
//! the auxiliary vector's address where the runtime's `getauxval`
//! reads it, points `tpidr_el0` at the thread control block the link
//! laid out in front of the main thread's thread-local block, calls
//! every constructor in list order with no arguments, as musl does,
//! hands argc/argv/envp to the entry function, and leaves through
//! `exit_group` with what the entry returned. The three values live
//! in callee-saved registers across the constructors.
//!
//! ```text
//!   ldr  x19, [sp]           ; argc
//!   add  x20, sp, #8         ; argv
//!   add  x21, x20, x19, lsl #3
//!   add  x21, x21, #8        ; envp
//!   mov  x9, x21
//! 1:ldr  x10, [x9]
//!   add  x9, x9, #8
//!   cbnz x10, 1b             ; x9: the auxiliary vector
//!   mov  x10, #auxv_word     ; movz + 2 movk
//!   str  x9, [x10]
//!   mov  x16, #tcb           ; movz + 2 movk
//!   msr  tpidr_el0, x16
//!   mov  x22, #ctors_start   ; movz + 2 movk
//!   mov  x23, #ctors_end     ; movz + 2 movk
//! 2:cmp  x22, x23
//!   b.hs 3f
//!   ldr  x9, [x22]
//!   add  x22, x22, #8
//!   blr  x9
//!   b    2b
//! 3:mov  x0, x19
//!   mov  x1, x20
//!   mov  x2, x21
//!   bl   <entry>
//!   movz x8, #94             ; exit_group
//!   svc  #0
//! ```

use torajs_codegen::isa::arm64::enc::{
    add_imm, add_reg_lsl, b_cond_imm19, b_imm26, bl_imm26, blr_reg, cbnz_x, cmp_reg, cond,
    ldr_x_imm12, mov_x_reg, movk_imm, movz_imm, str_x_imm12,
};
use torajs_codegen::reg::Gpr;
use torajs_syscall::sysno_linux_aarch64::SYS_EXIT_GROUP;

use super::{ElfLinkError, start_x86_64};
use crate::elf::read::member_obj::ElfMachine;
use crate::isa_arm64::patch_branch26;

/// The link-defined word `_start` stores the auxiliary vector's address
/// in, by its C name.
pub const AUXV_SYM: &str = "__torajs_auxv";

/// `msr tpidr_el0, x16`.
const MSR_TPIDR_EL0_X16: u32 = 0xD51B_D050;
/// `svc #0`.
const SVC_0: u32 = 0xD400_0001;

/// Byte size of the AArch64 `_start`.
const START_SIZE: u64 = 34 * 4;

/// Byte size of `machine`'s `_start`.
pub fn start_size(machine: ElfMachine) -> u64 {
    match machine {
        ElfMachine::Aarch64 => START_SIZE,
        ElfMachine::X86_64 => start_x86_64::START_SIZE,
    }
}

/// `machine`'s `_start` at `at.start`.
pub fn start_bytes(machine: ElfMachine, at: StartAt) -> Result<Vec<u8>, ElfLinkError> {
    match machine {
        ElfMachine::Aarch64 => start_arm64(at),
        ElfMachine::X86_64 => Ok(start_x86_64::start_bytes(at)),
    }
}

/// The addresses `_start` is built against.
#[derive(Debug, Clone, Copy)]
pub struct StartAt {
    /// Where `_start` itself sits.
    pub start: u64,
    pub entry: u64,
    /// The thread control block.
    pub tcb: u64,
    /// The word the auxiliary vector's address goes in.
    pub auxv: u64,
    /// `[start, end)` of the constructor lists.
    pub ctors: (u64, u64),
}

/// `movz` + two `movk` loading the 48-bit address `a` into `rd`.
fn mov48(rd: Gpr, a: u64) -> [u32; 3] {
    debug_assert!(a >> 48 == 0, "a static executable sits below 2^48");
    [
        movz_imm(rd, a as u16, 0),
        movk_imm(rd, (a >> 16) as u16, 1),
        movk_imm(rd, (a >> 32) as u16, 2),
    ]
}

/// The AArch64 instructions of `_start` at `at.start`; an entry out of
/// the `bl`'s reach is an error.
fn start_arm64(at: StartAt) -> Result<Vec<u8>, ElfLinkError> {
    let bl_at = at.start + 31 * 4;
    let bl = patch_branch26(bl_imm26(0), at.entry.wrapping_sub(bl_at) as i64).map_err(|_| {
        ElfLinkError::BranchOutOfRange {
            site: bl_at,
            target: at.entry,
        }
    })?;
    let mut words = vec![
        ldr_x_imm12(Gpr::X19, Gpr::SP, 0),
        add_imm(Gpr::X20, Gpr::SP, 8),
        add_reg_lsl(Gpr::X21, Gpr::X20, Gpr::X19, 3),
        add_imm(Gpr::X21, Gpr::X21, 8),
        mov_x_reg(Gpr::X9, Gpr::X21),
        ldr_x_imm12(Gpr::X10, Gpr::X9, 0),
        add_imm(Gpr::X9, Gpr::X9, 8),
        cbnz_x(Gpr::X10, -8),
    ];
    words.extend(mov48(Gpr::X10, at.auxv));
    words.push(str_x_imm12(Gpr::X9, Gpr::X10, 0));
    words.extend(mov48(Gpr::X16, at.tcb));
    words.push(MSR_TPIDR_EL0_X16);
    words.extend(mov48(Gpr::X22, at.ctors.0));
    words.extend(mov48(Gpr::X23, at.ctors.1));
    words.extend([
        cmp_reg(Gpr::X22, Gpr::X23),
        b_cond_imm19(cond::HS, 5 * 4),
        ldr_x_imm12(Gpr::X9, Gpr::X22, 0),
        add_imm(Gpr::X22, Gpr::X22, 8),
        blr_reg(Gpr::X9),
        b_imm26(-5 * 4),
        mov_x_reg(Gpr::X0, Gpr::X19),
        mov_x_reg(Gpr::X1, Gpr::X20),
        mov_x_reg(Gpr::X2, Gpr::X21),
        bl,
        movz_imm(Gpr::X8, SYS_EXIT_GROUP as u16, 0),
        SVC_0,
    ]);
    let out: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    debug_assert_eq!(out.len() as u64, START_SIZE);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_runs_the_constructors_then_the_entry_and_exits() {
        let b = start_arm64(StartAt {
            start: 0x40_0200,
            entry: 0x40_1000,
            tcb: 0x41_0010,
            auxv: 0x41_0800,
            ctors: (0x40_8000, 0x40_8010),
        })
        .unwrap();
        assert_eq!(b.len() as u64, START_SIZE);
        let word =
            |i: usize| u32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        assert_eq!(word(0), 0xF940_03F3); // ldr x19, [sp]
        assert_eq!(word(7), 0xB5FF_FFCA); // cbnz x10, -8
        assert_eq!(word(11), 0xF900_0149); // str x9, [x10]
        assert_eq!(word(12), 0xD280_0210); // movz x16, #0x0010
        assert_eq!(word(15), MSR_TPIDR_EL0_X16);
        assert_eq!(word(22), 0xEB17_02DF); // cmp x22, x23
        assert_eq!(word(23), 0x5400_00A2); // b.hs +20
        assert_eq!(word(26), 0xD63F_0120); // blr x9
        assert_eq!(word(27), 0x17FF_FFFB); // b -20
        // bl: (0x401000 - (0x400200 + 31 * 4)) / 4 = 0x361
        assert_eq!(word(31), 0x9400_0000 | 0x361);
        assert_eq!(word(32), 0xD280_0BC8); // movz x8, #94
        assert_eq!(word(33), SVC_0);
    }

    /// An entry a word past the `bl`'s `± 128 MiB` is refused, the
    /// last word inside it is taken.
    #[test]
    fn an_entry_out_of_the_bl_reach_is_refused() {
        let start = 0x40_0200;
        let bl_at = start + 31 * 4;
        let at = |entry| StartAt {
            start,
            entry,
            tcb: 0x41_0010,
            auxv: 0x41_0800,
            ctors: (0x40_8000, 0x40_8010),
        };
        assert!(start_arm64(at(bl_at + (1 << 27) - 4)).is_ok());
        assert!(matches!(
            start_arm64(at(bl_at + (1 << 27))),
            Err(ElfLinkError::BranchOutOfRange { site, target })
                if site == bl_at && target == bl_at + (1 << 27)
        ));
    }
}
