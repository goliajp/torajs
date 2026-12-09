//! One function's body as x86-64 code: the prologue, the parameters'
//! entry moves and stack loads, the blocks in layout order with their
//! terminators, and the branches resolved once every block's offset is
//! known.
//!
//! A branch starts in its two-byte rel8 form and moves to the rel32
//! form only when its target lies out of reach; the body is emitted
//! again until every branch reaches, as an assembler relaxes jumps.
//! Growing a branch only lengthens the code, so this ends.

use torajs_core::ssa::id_hash::HashMap;
use torajs_core::ssa::{BlockId, Function, Operand, Terminator, lowers_to_call};
use torajs_x86::{
    Cond, cmp_mi, jcc_rel8, jcc_rel32, jmp_rel8, jmp_rel32, mov_mr, mov_rm, mov_rr, movapd_xx,
    movsd_mx, movsd_xm, patch_rel32, test_rr, ud2,
};

use super::frame::{epilogue, in_slot_base, prologue, put};
use super::operand::{FpScratch, LHS, gpr_in, is_f64, mov_if, movapd_if, slot, spilled, xmm_in};
use super::regs::{gpr, xmm};
use super::{Unsupported, X86_64, call, inst, pop, refs, sibcall};
use crate::compile::sibcall::Sibling;
use crate::compile::throw_reg::Role;
use crate::compile::{EmittedBody, ModuleFacts, loop_ranges};
use crate::frame::FrameLayout;
use crate::isa::Isa;
use crate::reg::Reg;
use crate::regalloc::Assignment;
use crate::reloc::AsmReloc as Reloc;

/// A branch whose displacement is filled in once every block is placed.
struct Branch {
    /// Offset of the displacement field: one byte, or four when `long`.
    field: usize,
    long: bool,
    target: BlockId,
}

/// The code of a function with no instruction the emitters do not
/// cover, in throw register role `role`; `entry_loads` is whether its
/// pin cluster loads at entry.
pub(super) fn emit<C: Isa>(
    func: &Function,
    alloc: &Assignment,
    facts: &ModuleFacts,
    frame: &FrameLayout,
    (role, entry_loads): (Role, bool),
) -> Result<EmittedBody, Unsupported> {
    if entry_loads {
        return Err(Unsupported::PinEntry);
    }
    let sibs = sibcall::plan::<C>(func, alloc, (facts, role), frame);
    let mut long = Vec::new();
    loop {
        let (code, relocs, starts, branches) =
            emit_once::<C>(func, alloc, (facts, &sibs), frame, &long)?;
        let (code, short_misses) = resolve(code, &starts, &branches);
        if short_misses.is_empty() {
            let body = loop_ranges::emitted(func, code, relocs, &starts);
            return Ok(match frame.pops {
                0 => body,
                n => pop::with_c_entry::<C>(body, n),
            });
        }
        long.resize(branches.len(), false);
        for i in short_misses {
            long[i] = true;
        }
    }
}

type Placed = (Vec<u8>, Vec<Reloc>, HashMap<u32, u32>, Vec<Branch>);

/// The body with branch `i` in its long form where `long[i]`, its
/// relocations, the start of each block, and the branches still to
/// resolve; a block with a sibling call in `sibs` ends in it.
fn emit_once<C: Isa>(
    func: &Function,
    alloc: &Assignment,
    (facts, sibs): (&ModuleFacts, &[Option<Sibling>]),
    frame: &FrameLayout,
    long: &[bool],
) -> Result<Placed, Unsupported> {
    let mut code = Vec::new();
    let mut relocs = Vec::new();
    let mut starts = HashMap::default();
    let mut branches = Vec::new();
    prologue::<C>(frame, &mut code, &mut relocs);
    emit_entry_moves(&mut code, &alloc.param_entry_moves)?;
    emit_stack_param_loads::<C>(&mut code, alloc, frame);
    // instruction slots as the allocator numbers them: one per
    // instruction and one per terminator
    let mut site = 0u32;
    for (bi, block) in func.blocks.iter().enumerate() {
        starts.insert(block.id.0, code.len() as u32);
        let first = site;
        site += block.insts.len() as u32 + 1;
        let sib = sibs[bi].as_ref();
        let body = sib.map_or(block.insts.len(), |s| s.at);
        for (index, inst) in block.insts[..body].iter().enumerate() {
            let covered = if lowers_to_call(&inst.kind) {
                let at = first + index as u32;
                let sink = (&mut code, &mut relocs);
                call::emit::<C>(sink, func, inst, alloc, (&facts.fn_sigs, &facts.pops), at)
            } else {
                refs::emit((&mut code, &mut relocs), inst, alloc)
                    || inst::emit::<C>(&mut code, func, inst, alloc)
            };
            if !covered {
                return Err(Unsupported::Inst {
                    block: block.id,
                    index,
                });
            }
        }
        if let Some(s) = sib {
            sibcall::emit::<C>((&mut code, &mut relocs), s, alloc, facts, frame);
            continue;
        }
        let next = func.blocks.get(bi + 1).map(|b| b.id);
        let mut jump = |code: &mut Vec<u8>, cond: Option<Cond>, target: BlockId| {
            let i = branches.len();
            branches.push(branch(code, cond, target, long.get(i) == Some(&true)));
        };
        match &block.term {
            Terminator::Br(t) => {
                if Some(*t) != next {
                    jump(&mut code, None, *t);
                }
            }
            Terminator::CondBr {
                cond,
                then_blk,
                else_blk,
            } => {
                let (then_blk, else_blk) = (*then_blk, *else_blk);
                match cond {
                    Operand::ConstBool(c) => {
                        let t = if *c { then_blk } else { else_blk };
                        if Some(t) != next {
                            jump(&mut code, None, t);
                        }
                        continue;
                    }
                    _ => match spilled(cond, alloc) {
                        Some(m) => put(&mut code, cmp_mi(m, 0)),
                        None => {
                            let g = gpr_in(&mut code, cond, LHS, alloc);
                            put(&mut code, test_rr(g, g));
                        }
                    },
                }
                if Some(then_blk) == next {
                    jump(&mut code, Some(Cond::E), else_blk);
                } else {
                    jump(&mut code, Some(Cond::Ne), then_blk);
                    if Some(else_blk) != next {
                        jump(&mut code, None, else_blk);
                    }
                }
            }
            Terminator::Ret(value) => {
                if let Some(op) = value {
                    ret_value::<C>(&mut code, op, alloc);
                }
                epilogue::<C>(frame, &mut code);
                put(&mut code, pop::ret_of::<C>(frame));
            }
            Terminator::Unreachable => put(&mut code, ud2()),
        }
    }
    Ok((code, relocs, starts, branches))
}

/// `op` into the return register of its class.
fn ret_value<C: Isa>(code: &mut Vec<u8>, op: &Operand, alloc: &Assignment) {
    if is_f64(op, alloc) {
        let ret = xmm(C::FP_RET);
        let x = xmm_in(code, op, ret, LHS, alloc);
        movapd_if(code, ret, x);
    } else {
        let ret = gpr(C::RET);
        let g = gpr_in(code, op, ret, alloc);
        mov_if(code, ret, g);
    }
}

fn branch(code: &mut Vec<u8>, cond: Option<Cond>, target: BlockId, long: bool) -> Branch {
    let insn = match (cond, long) {
        (None, false) => jmp_rel8(0),
        (Some(c), false) => jcc_rel8(c, 0),
        (None, true) => jmp_rel32(),
        (Some(c), true) => jcc_rel32(c),
    };
    let field = code.len() + insn.rel32_at().map_or(1, usize::from);
    put(code, insn);
    Branch {
        field,
        long,
        target,
    }
}

/// `code` with every branch pointed at its target, and the indices of
/// the short branches whose target is out of their reach.
fn resolve(
    mut code: Vec<u8>,
    starts: &HashMap<u32, u32>,
    branches: &[Branch],
) -> (Vec<u8>, Vec<usize>) {
    let mut misses = Vec::new();
    for (i, b) in branches.iter().enumerate() {
        let target = starts[&b.target.0] as usize;
        if b.long {
            patch_rel32(&mut code, b.field, target);
            continue;
        }
        match i8::try_from(target as i64 - (b.field as i64 + 1)) {
            Ok(rel) => code[b.field] = rel as u8,
            Err(_) => misses.push(i),
        }
    }
    (code, misses)
}

/// The allocator's entry moves `(src, dst)`, ordered so that no move
/// overwrites a register another move still has to read.
///
/// They form no cycle, because no move's destination is another's
/// source: a move takes a param that crosses a call into a callee-saved
/// register or a spill slot, where no parameter arrives, or one that
/// arrives in a reserved register and crosses none into a caller-saved
/// register no read parameter arrives in; a reserved register is never
/// a destination. Before every move has run, nothing here writes a
/// reserved register (see [`Isa`]).
pub(super) fn emit_entry_moves(
    code: &mut Vec<u8>,
    moves: &[(Reg, Reg)],
) -> Result<(), Unsupported> {
    let mut pending = moves.to_vec();
    while !pending.is_empty() {
        let i = (pending.iter())
            .position(|&(_, d)| pending.iter().all(|&(s, _)| s != d))
            .expect("entry moves form no cycle");
        match pending.remove(i) {
            (Reg::Gpr(s), Reg::Gpr(d)) => put(code, mov_rr(gpr(d), gpr(s))),
            (Reg::Fpr(s), Reg::Fpr(d)) => put(code, movapd_xx(xmm(d), xmm(s))),
            (Reg::Gpr(s), Reg::SpillGpr(off)) => put(code, mov_mr(slot(off), gpr(s))),
            (Reg::Fpr(s), Reg::SpillFpr(off)) => put(code, movsd_mx(slot(off), xmm(s))),
            _ => return Err(Unsupported::ParamEntry),
        }
    }
    Ok(())
}

/// Each parameter that arrives on the stack copied to its home, from
/// the caller's outgoing slots.
fn emit_stack_param_loads<C: Isa>(code: &mut Vec<u8>, alloc: &Assignment, frame: &FrameLayout) {
    let base = in_slot_base::<C>(frame);
    for &(j, dst) in &alloc.stack_param_entry_loads {
        let m = slot(base + j * 8);
        match dst {
            Reg::Gpr(d) => put(code, mov_rm(gpr(d), m)),
            Reg::Fpr(d) => put(code, movsd_xm(xmm(d), m)),
            Reg::SpillGpr(off) => {
                let t = gpr(X86_64::RESERVED_OP_SCRATCH[3]);
                put(code, mov_rm(t, m));
                put(code, mov_mr(slot(off), t));
            }
            Reg::SpillFpr(off) => {
                put(code, movsd_xm(C::FLHS, m));
                put(code, movsd_mx(slot(off), C::FLHS));
            }
        }
    }
}
