//! The AArch64 prologue and epilogue of a [`FrameLayout`].

use super::enc::{
    add_imm, add_imm_lsl12, ldp_post_index, ldp_x_off, movz_imm, stp_pre_index, stp_x_off, sub_imm,
    sub_imm_lsl12,
};
use super::slot;
use crate::frame::FrameLayout;
use crate::isa::{Arm64, Isa};
use crate::reg::{Fpr, Gpr};

/// Largest byte offset a signed-offset STP / LDP pair encodes (imm7 × 8).
const PAIR_OFF_MAX: u32 = 504;

impl FrameLayout {
    /// Emit the callee-save area stores (prologue) or loads
    /// (epilogue). Each used register gets an 8-byte slot stacked above
    /// the alloca/spill region (base = `alloca_bytes`), in
    /// `CALLEE_SAVED_SCRATCH` / `FP_CALLEE_SAVED_SCRATCH` order; two
    /// neighbouring GPRs share an STP / LDP while the pair's offset
    /// fits the instruction, everything else takes single STR / LDR.
    fn emit_callee_saves(&self, bytes: &mut Vec<u8>, restore: bool) {
        let gprs: Vec<Gpr> = Arm64::CALLEE_SAVED_SCRATCH
            .iter()
            .copied()
            .filter(|g| self.callee_saved_gpr_mask & (1 << g.number()) != 0)
            .collect();
        let fprs: Vec<Fpr> = Arm64::FP_CALLEE_SAVED_SCRATCH
            .iter()
            .copied()
            .filter(|v| self.callee_saved_fpr_mask & (1 << v.number()) != 0)
            .collect();
        let mut off = self.alloca_bytes;
        for pair in gprs.chunks(2) {
            match pair {
                [a, b] if off <= PAIR_OFF_MAX => {
                    let word = if restore { ldp_x_off } else { stp_x_off };
                    write_word(bytes, word(*a, *b, Gpr::SP, off as i32));
                }
                _ => {
                    for (k, g) in pair.iter().enumerate() {
                        let at = off + 8 * k as u32;
                        if restore {
                            slot::sp_ldr_x(bytes, *g, at);
                        } else {
                            slot::sp_str_x(bytes, *g, at);
                        }
                    }
                }
            }
            off += 8 * pair.len() as u32;
        }
        // FP registers stay single: on Apple cores an 8-byte FP reload
        // of half an `stp d, d` pair misses store-to-load forwarding,
        // and the early-return path of a small recursive function hits
        // it on every call (fib40 +37% measured).
        for v in fprs {
            if restore {
                slot::sp_ldr_d(bytes, v, off);
            } else {
                slot::sp_str_d(bytes, v, off);
            }
            off += 8;
        }
    }

    /// Emit the prologue into `bytes`. No-op when trivial.
    pub fn emit_prologue(&self, bytes: &mut Vec<u8>) {
        if self.is_trivial() {
            return;
        }
        // STP x29, x30, [sp, #-16]!  — save FP/LR, sp -= 16
        write_word(bytes, stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16));
        // MOV x29, sp = ADD x29, sp, #0  — FP anchors at saved-FP location
        write_word(bytes, add_imm(Gpr::X29, Gpr::SP, 0));
        // SUB sp, sp, #frame_size  — carve alloca + spill + callee-save.
        // Sizes past imm12 split into a shifted-imm pair
        // (SUB #hi, LSL #12 + SUB #lo). Slot accesses past the
        // scaled-imm12 range take the IP0-based form (`compile::slot`,
        // rotation 626 — the 32 KiB cap that stood here refused a
        // class body with five thousand private fields); what remains
        // is the pair's own 16 MiB.
        sub_sp(bytes, self.frame_size());
        // Save callee-saved registers into the area above alloca/spill.
        self.emit_callee_saves(bytes, /*restore=*/ false);
        if let Some(g) = self.zeroed {
            write_word(bytes, movz_imm(g, 0, 0));
        }
    }

    /// Emit the epilogue into `bytes`. No-op when trivial. RET is
    /// emitted separately by `compile::emit_terminator` immediately
    /// after this.
    pub fn emit_epilogue(&self, bytes: &mut Vec<u8>) {
        self.emit_epilogue_past(bytes, 0);
    }

    /// The epilogue, sp left `past` bytes above where the caller had
    /// it: the incoming stack arguments of a function that releases
    /// its own (isa/arm64/pop.rs).
    ///
    /// The frame record comes back first whenever its slot is in reach
    /// of a signed-offset LDP (the order Apple clang emits): the load
    /// of x30 then depends only on the sp the epilogue starts from, so
    /// the return address is ready while the callee-saves still load.
    /// Restoring it last, behind the ADD that releases the frame, left
    /// RET waiting on that chain; a 2000-deep recursion, which has
    /// outrun the return-address predictor, ran 3% slower for it.
    pub(super) fn emit_epilogue_past(&self, bytes: &mut Vec<u8>, past: u32) {
        if self.is_trivial() {
            add_sp(bytes, past);
            return;
        }
        let total = self.frame_size();
        if total > 0 && total <= PAIR_OFF_MAX {
            write_word(bytes, ldp_x_off(Gpr::X29, Gpr::X30, Gpr::SP, total as i32));
            self.emit_callee_saves(bytes, /*restore=*/ true);
            add_sp(bytes, total + 16 + past);
            return;
        }
        // Restore callee-saved registers (offsets still valid — sp is
        // at the bottom of the frame until the ADD below).
        self.emit_callee_saves(bytes, /*restore=*/ true);
        add_sp(bytes, total);
        // LDP x29, x30, [sp], #16: restore FP/LR, and release the
        // arguments with them while the post-index reaches
        let post = if 16 + past <= PAIR_OFF_MAX {
            16 + past
        } else {
            16
        };
        write_word(
            bytes,
            ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, post as i32),
        );
        add_sp(bytes, 16 + past - post);
    }

    /// The frame record and the callee-saved registers restored while
    /// sp still points at the bottom of the frame: the epilogue's loads
    /// without its releases.
    pub(super) fn emit_restores(&self, bytes: &mut Vec<u8>) {
        let total = self.frame_size();
        if total <= PAIR_OFF_MAX {
            write_word(bytes, ldp_x_off(Gpr::X29, Gpr::X30, Gpr::SP, total as i32));
        } else {
            slot::sp_ldr_x(bytes, Gpr::X29, total);
            slot::sp_ldr_x(bytes, Gpr::X30, total + 8);
        }
        self.emit_callee_saves(bytes, /*restore=*/ true);
    }
}

/// `ADD sp, sp, #n`: a shifted-immediate pair past imm12, nothing for 0.
pub(super) fn add_sp(bytes: &mut Vec<u8>, n: u32) {
    adjust_sp(bytes, n, (add_imm_lsl12, add_imm));
}

/// `SUB sp, sp, #n`, as [`add_sp`].
pub(super) fn sub_sp(bytes: &mut Vec<u8>, n: u32) {
    adjust_sp(bytes, n, (sub_imm_lsl12, sub_imm));
}

type Imm12Form = fn(Gpr, Gpr, u16) -> u32;

fn adjust_sp(bytes: &mut Vec<u8>, n: u32, (hi_form, lo_form): (Imm12Form, Imm12Form)) {
    assert!(
        n < slot::FRAME_BYTES_MAX,
        "sp adjustment {n} exceeds the 16 MiB shifted-immediate bound"
    );
    let (hi, lo) = (n >> 12, n & 0xFFF);
    if hi > 0 {
        write_word(bytes, hi_form(Gpr::SP, Gpr::SP, hi as u16));
    }
    if lo > 0 {
        write_word(bytes, lo_form(Gpr::SP, Gpr::SP, lo as u16));
    }
}

fn write_word(bytes: &mut Vec<u8>, word: u32) {
    bytes.extend_from_slice(&word.to_le_bytes());
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
