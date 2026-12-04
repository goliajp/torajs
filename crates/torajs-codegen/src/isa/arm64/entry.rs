//! Function entry: the prologue, then the call-crossing params moved
//! out of their arg registers and the stack params copied into their
//! homes.

use torajs_core::ssa::Function;

use super::pin_reg::PinRole;
use super::{FP_SCRATCH_LHS, OP_SCRATCH_LHS, slot, write_u32};
use crate::frame::FrameLayout;
use crate::isa::Arm64;
use crate::isa::arm64::enc::{mov_d_reg, mov_x_reg};
use crate::reg::Reg;
use crate::regalloc::Assignment;
use crate::shrink_wrap::ShrinkWrap;

// No parameter arrives in, and no return value leaves through, a reserved
// scratch register: the entry needs no staging moves, and the prologue
// and pin loads may run before the entry moves.
const _: () = {
    use crate::isa::{Isa, fpr_mask, gpr_mask};
    assert!(gpr_mask(Arm64::ARG) & gpr_mask(Arm64::RESERVED_OP_SCRATCH) == 0);
    assert!(gpr_mask(&[Arm64::RET]) & gpr_mask(Arm64::RESERVED_OP_SCRATCH) == 0);
    assert!(fpr_mask(Arm64::FP_ARG) & fpr_mask(Arm64::FP_RESERVED_OP_SCRATCH) == 0);
    assert!(fpr_mask(&[Arm64::FP_RET]) & fpr_mask(Arm64::FP_RESERVED_OP_SCRATCH) == 0);
};

/// Copy each stack param (9th+ argument of a register class) from the
/// caller's outgoing area into the home the allocator picked. The
/// incoming slots sit just above this frame: past the SP carve
/// (`frame_size`) and the FP/LR pair the prologue pushed — or at
/// `sp + j*8` directly when the frame is trivial (no prologue at
/// all). This is the only place the body ever touches the caller's
/// frame; everything downstream reads the copied home.
fn emit_stack_param_loads(bytes: &mut Vec<u8>, alloc: &Assignment, frame: &FrameLayout) {
    if alloc.stack_param_entry_loads.is_empty() {
        return;
    }
    let base = in_slot_base(frame);
    for &(slot, dst) in &alloc.stack_param_entry_loads {
        let off = base + slot * 8;
        match dst {
            Reg::Gpr(d) => slot::sp_ldr_x(bytes, d, off),
            Reg::Fpr(d) => slot::sp_ldr_d(bytes, d, off),
            Reg::SpillGpr(soff) => {
                slot::sp_ldr_x(bytes, OP_SCRATCH_LHS, off);
                slot::sp_str_x(bytes, OP_SCRATCH_LHS, soff);
            }
            Reg::SpillFpr(soff) => {
                slot::sp_ldr_d(bytes, FP_SCRATCH_LHS, off);
                slot::sp_str_d(bytes, FP_SCRATCH_LHS, soff);
            }
        }
    }
}

/// Where incoming stack slot 0 sits from this frame's sp: past the
/// frame and its FP/LR pair, or at sp itself for a trivial frame.
pub(super) fn in_slot_base(frame: &FrameLayout) -> u32 {
    if frame.is_trivial() {
        0
    } else {
        frame.frame_size() + 16
    }
}

/// Emit param moves `(src, dst)`: the allocator's entry moves, which
/// relocate each call-crossing param from its caller-saved arg register
/// into the callee-saved register (or spill slot) it was assigned,
/// immediately after the prologue saved those registers; or a
/// shrink-wrap plan's staging moves.
pub(super) fn emit_param_entry_moves(bytes: &mut Vec<u8>, moves: &[(Reg, Reg)]) {
    for &(src, dst) in moves {
        match (src, dst) {
            (Reg::Gpr(s), Reg::Gpr(d)) => write_u32(bytes, mov_x_reg(d, s)),
            (Reg::Fpr(s), Reg::Fpr(d)) => write_u32(bytes, mov_d_reg(d, s)),
            (Reg::Gpr(s), Reg::SpillGpr(off)) => slot::sp_str_x(bytes, s, off),
            (Reg::Fpr(s), Reg::SpillFpr(off)) => slot::sp_str_d(bytes, s, off),
            other => unreachable!("param entry move with mismatched reg classes: {other:?}"),
        }
    }
}

/// Open the function's frame on entry: the prologue, then the
/// parameters moved to their homes. With a shrink-wrap save point,
/// returned, the prologue opens that block instead, and the blocks
/// ahead of it run frameless (see shrink_wrap.rs).
pub(super) fn open_frame(
    bytes: &mut Vec<u8>,
    func: &Function,
    alloc: &Assignment,
    frame: &FrameLayout,
    pin: PinRole,
) -> Option<ShrinkWrap> {
    // an entry loads x27 / x28 only once the prologue has saved them
    let shrink = if frame.is_trivial() || pin.is_entry() {
        None
    } else {
        crate::shrink_wrap::plan::<Arm64>(func, alloc)
    };
    match &shrink {
        None => {
            frame.emit_prologue(bytes);
            pin.emit_entry_loads(bytes);
            // Relocate call-crossing params out of their (caller-saved) arg
            // registers into the callee-saved registers the allocator picked,
            // now that the prologue has saved those registers' prior contents.
            emit_param_entry_moves(bytes, &alloc.param_entry_moves);
            emit_stack_param_loads(bytes, alloc, frame);
        }
        Some(sw) => emit_param_entry_moves(bytes, &sw.stage_moves),
    }
    shrink
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::{ModuleFacts, compile_function_with};
    use crate::isa::Isa;
    use crate::linear_scan::allocate_linear_scan;
    use torajs_core::ssa::{BinOp, FuncId, InstKind, Operand, Terminator, Type};

    /// Registers an instruction word of a function's entry writes:
    /// integer register `n` as `n` (31 is sp / xzr), floating-point
    /// register `n` as `32 + n`.
    fn written(w: u32) -> Vec<u32> {
        let (rt, rn, rt2) = (w & 31, (w >> 5) & 31, (w >> 10) & 31);
        let fp = ((w >> 26) & 1) * 32;
        // loads and stores: op0 bits 27 / 25 are 1 / 0
        if (w >> 25) & 0b101 == 0b100 {
            let pair = (w >> 27) & 0b111 == 0b101;
            let load = if pair {
                (w >> 22) & 1 == 1
            } else {
                (w >> 22) & 0b11 != 0
            };
            let writeback = if pair {
                matches!((w >> 23) & 0b11, 0b01 | 0b11)
            } else {
                (w >> 24) & 1 == 0 && (w >> 21) & 1 == 0 && matches!((w >> 10) & 0b11, 0b01 | 0b11)
            };
            let mut out = Vec::new();
            if writeback {
                out.push(rn);
            }
            if load {
                out.push(rt + fp);
                if pair {
                    out.push(rt2 + fp);
                }
            }
            return out;
        }
        // scalar floating-point data processing: op0 bits 27:25 are 111
        let fp_dp = (w >> 25) & 0b111 == 0b111;
        vec![rt + if fp_dp { 32 } else { 0 }]
    }

    /// `fn f(a, b, c) { g(); a + b + c }`: every param crosses the call
    /// and moves out of its arg register after the prologue.
    #[test]
    fn the_entry_writes_no_reserved_register_before_the_entry_moves_have_run() {
        let mut f = Function::new("f", Type::I64);
        let entry = f.add_block();
        let [a, b, c] = ["a", "b", "c"].map(|n| f.add_param(Type::I64, n));
        f.append_inst(
            entry,
            InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                Vec::new(),
            ),
            Type::I64,
            None,
        );
        let add = |f: &mut Function, x, y| {
            let kind = InstKind::BinOp(BinOp::Add, Operand::Value(x), Operand::Value(y));
            f.append_inst(entry, kind, Type::I64, None)
        };
        let ab = add(&mut f, a, b);
        let r = add(&mut f, ab, c);
        f.set_term(entry, Terminator::Ret(Some(Operand::Value(r))));
        let alloc = allocate_linear_scan::<Arm64>(&f);
        assert_eq!(alloc.param_entry_moves.len(), 3, "the shape under test");
        // the moves' own targets: what shows the decoder sees writes
        let dsts: Vec<u32> = (alloc.param_entry_moves.iter())
            .filter_map(|(_, d)| match d {
                Reg::Gpr(g) => Some(g.number() as u32),
                _ => None,
            })
            .collect();
        let mut moves = Vec::new();
        emit_param_entry_moves(&mut moves, &alloc.param_entry_moves);
        let code = compile_function_with::<Arm64>(&f, alloc, &ModuleFacts::default()).bytes;
        let at = code
            .windows(moves.len())
            .position(|w| w == moves.as_slice())
            .expect("the entry moves are emitted as one run");
        let reserved: Vec<u32> = (Arm64::RESERVED_OP_SCRATCH.iter().map(|g| g.number() as u32))
            .chain(
                Arm64::FP_RESERVED_OP_SCRATCH
                    .iter()
                    .map(|v| 32 + v.number() as u32),
            )
            .collect();
        let mut seen = Vec::new();
        for word in code[..at + moves.len()].chunks(4) {
            let w = u32::from_le_bytes(word.try_into().unwrap());
            let regs = written(w);
            let hit: Vec<&u32> = regs.iter().filter(|r| reserved.contains(r)).collect();
            assert!(hit.is_empty(), "{w:#010x} writes {hit:?}");
            seen.extend(regs);
        }
        assert!(dsts.iter().all(|d| seen.contains(d)), "{dsts:?} {seen:?}");
    }
}
