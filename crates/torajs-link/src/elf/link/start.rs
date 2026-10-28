//! `_start` of a static AArch64 Linux executable: the kernel enters it
//! with `argc` at `sp`, `argv` right after, `envp` after argv's null,
//! and no thread pointer. It hands the three to the entry function,
//! points `tpidr_el0` at the thread control block the link laid out
//! in front of the main thread's thread-local block, and leaves
//! through `exit_group` with what the entry returned.
//!
//! ```text
//!   ldr  x0, [sp]            ; argc
//!   add  x1, sp, #8          ; argv
//!   add  x2, x1, x0, lsl #3
//!   add  x2, x2, #8          ; envp
//!   movz x16, #tcb[15:0]
//!   movk x16, #tcb[31:16], lsl #16
//!   movk x16, #tcb[47:32], lsl #32
//!   msr  tpidr_el0, x16
//!   bl   <entry>
//!   movz x8, #94             ; exit_group
//!   svc  #0
//! ```

use torajs_codegen::enc::{add_imm, add_reg_lsl, bl_imm26, ldr_x_imm12, movk_imm, movz_imm};
use torajs_codegen::reg::Gpr;

/// `msr tpidr_el0, x16`.
const MSR_TPIDR_EL0_X16: u32 = 0xD51B_D050;
/// `svc #0`.
const SVC_0: u32 = 0xD400_0001;
/// `exit_group(2)` on AArch64 Linux.
const SYS_EXIT_GROUP: u16 = 94;

/// Byte size of the bytes [`start_bytes`] returns.
pub const START_SIZE: u64 = 11 * 4;

/// The instructions, for `_start` at `start`, calling `entry`, with
/// the thread control block at `tcb`.
pub fn start_bytes(start: u64, entry: u64, tcb: u64) -> Vec<u8> {
    let bl_at = start + 8 * 4;
    let words = [
        ldr_x_imm12(Gpr::X0, Gpr::SP, 0),
        add_imm(Gpr::X1, Gpr::SP, 8),
        add_reg_lsl(Gpr::X2, Gpr::X1, Gpr::X0, 3),
        add_imm(Gpr::X2, Gpr::X2, 8),
        movz_imm(Gpr::X16, tcb as u16, 0),
        movk_imm(Gpr::X16, (tcb >> 16) as u16, 1),
        movk_imm(Gpr::X16, (tcb >> 32) as u16, 2),
        MSR_TPIDR_EL0_X16,
        bl_imm26((entry as i64 - bl_at as i64) as i32),
        movz_imm(Gpr::X8, SYS_EXIT_GROUP, 0),
        SVC_0,
    ];
    let out: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    debug_assert_eq!(out.len() as u64, START_SIZE);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_reaches_the_entry_and_exits() {
        let b = start_bytes(0x40_0200, 0x40_1000, 0x41_0010);
        assert_eq!(b.len() as u64, START_SIZE);
        let word =
            |i: usize| u32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        assert_eq!(word(0), 0xF940_03E0); // ldr x0, [sp]
        assert_eq!(word(7), MSR_TPIDR_EL0_X16);
        // bl: (0x401000 - 0x400220) / 4 = 0x378
        assert_eq!(word(8), 0x9400_0000 | 0x378);
        assert_eq!(word(9), 0xD280_0BC8); // movz x8, #94
        assert_eq!(word(10), SVC_0);
        // movz/movk carry the tcb address
        assert_eq!(word(4), 0xD280_0210); // movz x16, #0x0010
        assert_eq!(word(5), 0xF2A0_0830); // movk x16, #0x41, lsl #16
    }
}
