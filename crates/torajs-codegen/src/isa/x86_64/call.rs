//! Calls under System V (§3.2): a direct call to a function of the
//! module, an indirect call through a register, the C library's
//! `fmod` for a floating-point remainder, and the release (rc_dec.rs),
//! which calls only on its slow arm.
//!
//! Around the call, every value the allocator keeps in a caller-saved
//! register across it is stored to its slot and reloaded after; the
//! result comes back in rax or xmm0. A callee returning a bool or a
//! 32-bit integer leaves the bits of rax above it unspecified (§3.2.3),
//! so a bool is widened from al and an I32 from eax, zero-extended as
//! an I32 load leaves it. rsp is 16-byte aligned at the
//! `call`: the frame of a function that calls is never trivial, and
//! its size is a multiple of 16 (frame.rs).
//!
//! A direct call is `call rel32` with a [`RelocKind::CallSite`] at its
//! rel32 field, pre-filled with the `R_X86_64_PLT32` addend, -4.
//! Nothing sets al, the count of vector registers a variadic callee
//! reads: no callee here is variadic.

use torajs_core::ssa::{BinOp, Function, Inst, InstKind, Operand, Type, ValueId};
use torajs_x86::{
    Gpr as X, call_r, call_rel32, mov_mr, mov_rm, mov32_rr, movsd_mx, movsd_xm, movzx8_rr,
};

use super::X86_64;
use super::call_args;
use super::frame::put;
use super::operand::{gpr_in, mov_if, movapd_if, slot};
use super::regs::{gpr, xmm};
use crate::isa::Isa;
// spelled as Mach-O spells it, like every literal the generated code
// names; a link for another format respells it
use crate::reg::Reg;
use crate::regalloc::Assignment;
use crate::reloc::{AsmCallTarget as CallTarget, AsmReloc as Reloc, AsmRelocKind as RelocKind};

/// Where an indirect call's target waits while the arguments are put
/// in place, which never write it.
const TARGET: X = gpr(X86_64::RESERVED_OP_SCRATCH[3]);

/// Emits `inst`, a call at slot `site`; `false`, with nothing
/// written, when it is not covered. `fn_sigs` are the parameter types
/// of the module's functions, `pops` the stack slots each releases
/// itself (pop.rs; empty when none does).
pub(super) fn emit<C: Isa>(
    (code, relocs): (&mut Vec<u8>, &mut Vec<Reloc>),
    func: &Function,
    inst: &Inst,
    alloc: &Assignment,
    (fn_sigs, pops): (&crate::compile::ParamTypes, &[u32]),
    site: u32,
) -> bool {
    let args: &[Operand] = match &inst.kind {
        InstKind::Call(_, args) | InstKind::CallIndirect(_, _, _, args) => args,
        InstKind::BinOp(BinOp::FRem, ..) | InstKind::RcDecAny(_) => &[],
        _ => return false,
    };
    let vector = |op: &Operand| matches!(op, Operand::Value(v) if matches!(func.value_type(*v), Type::Vec(_)));
    if args.iter().any(vector)
        || alloc
            .vec_call_saves
            .get(&site)
            .is_some_and(|s| !s.is_empty())
    {
        return false;
    }
    // a call-defined member of a coalesced class lands in the saved
    // register, which must not be reloaded over it
    let result_home = (inst.result)
        .filter(|&r| alloc.contains(r))
        .map(|r| alloc.of(r));
    let saves: Vec<(Reg, u32)> = (alloc.call_saves.get(&site).into_iter().flatten())
        .copied()
        .filter(|&(reg, _)| Some(reg) != result_home)
        .collect();
    // the release calls only on its slow arm, which stores and reloads
    // these itself
    if let InstKind::RcDecAny(v) = &inst.kind {
        super::rc_dec::dec_any::<C>((code, relocs), v, alloc, &saves);
        return true;
    }
    store_saves(code, &saves);
    match &inst.kind {
        InstKind::Call(f, args) => {
            let param_types = fn_sigs.get(f.0 as usize);
            call_args::pass::<C>(code, (args, C::SHADOW_BYTES), alloc, param_types);
            match pops.get(f.0 as usize).copied().unwrap_or(0) {
                0 => call_to(code, relocs, CallTarget::Func((*f).fid())),
                n => super::pop::call_to::<C>(code, relocs, ((*f).fid(), n)),
            }
        }
        InstKind::CallIndirect(_, _, target, args) => indirect::<C>(code, target, args, alloc),
        InstKind::BinOp(_, a, b) => {
            let args = [*a, *b];
            let fp = Some(&[Type::F64, Type::F64][..]);
            call_args::pass::<C>(code, (&args, C::SHADOW_BYTES), alloc, fp);
            call_to(
                code,
                relocs,
                CallTarget::Extern(crate::reloc::CodeRef::Helper(
                    crate::reloc::CodegenHelper::Fmod,
                )),
            );
        }
        _ => unreachable!("matched above"),
    }
    if let Some(r) = inst.result {
        take_result::<C>(code, r, func.value_type(r), alloc);
    }
    reload_saves(code, &saves);
    true
}

/// Each value a call site saves, stored to its slot.
pub(super) fn store_saves(code: &mut Vec<u8>, saves: &[(Reg, u32)]) {
    for &(reg, off) in saves {
        match reg {
            Reg::Gpr(g) => put(code, mov_mr(slot(off), gpr(g))),
            Reg::Fpr(f) => put(code, movsd_mx(slot(off), xmm(f))),
            other => unreachable!("a saved register is a register: {other:?}"),
        }
    }
}

/// Each value a call site saves, reloaded from its slot.
pub(super) fn reload_saves(code: &mut Vec<u8>, saves: &[(Reg, u32)]) {
    for &(reg, off) in saves {
        match reg {
            Reg::Gpr(g) => put(code, mov_rm(gpr(g), slot(off))),
            Reg::Fpr(f) => put(code, movsd_xm(xmm(f), slot(off))),
            other => unreachable!("a saved register is a register: {other:?}"),
        }
    }
}

/// `call rel32` to `target`, recorded at its rel32 field.
pub(super) fn call_to(code: &mut Vec<u8>, relocs: &mut Vec<Reloc>, target: CallTarget) {
    rel32_to(code, relocs, call_rel32(), target);
}

/// `insn`, a `call` or `jmp` with a rel32 field, to `target`, recorded
/// at that field.
pub(super) fn rel32_to(
    code: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    insn: torajs_x86::Insn,
    target: CallTarget,
) {
    let field = code.len() + usize::from(insn.rel32_at().expect("a rel32 field"));
    relocs.push(Reloc {
        byte_offset: u32::try_from(field).expect("a body below 4 GiB"),
        kind: RelocKind::CallSite { target },
    });
    put(code, insn);
}

/// The arguments, then `call` through the target's register: its own
/// when the arguments leave it alone, else r11, where a target in an
/// argument register moves before they are put in place and any other
/// is loaded after.
fn indirect<C: Isa>(code: &mut Vec<u8>, target: &Operand, args: &[Operand], alloc: &Assignment) {
    let args = (args, C::SHADOW_BYTES);
    let home = match target {
        Operand::Value(v) => match alloc.of(*v) {
            Reg::Gpr(g) => Some(g),
            _ => None,
        },
        _ => None,
    };
    let reg = match home {
        Some(g) if C::ARG.contains(&g) => {
            put(code, torajs_x86::mov_rr(TARGET, gpr(g)));
            call_args::pass::<C>(code, args, alloc, None);
            TARGET
        }
        Some(g) => {
            call_args::pass::<C>(code, args, alloc, None);
            gpr(g)
        }
        None => {
            call_args::pass::<C>(code, args, alloc, None);
            gpr_in(code, target, TARGET, alloc)
        }
    };
    put(code, call_r(reg));
}

/// The result from rax or xmm0 to its home, a bool or an I32 widened
/// on the way.
fn take_result<C: Isa>(code: &mut Vec<u8>, r: ValueId, ty: Type, alloc: &Assignment) {
    let (ret, fp_ret) = (gpr(C::RET), xmm(C::FP_RET));
    let widen = |code: &mut Vec<u8>, dst: X| match ty {
        Type::Bool => put(code, movzx8_rr(dst, ret)),
        Type::I32 => put(code, mov32_rr(dst, ret)),
        _ => mov_if(code, dst, ret),
    };
    match alloc.of(r) {
        Reg::Gpr(g) => widen(code, gpr(g)),
        Reg::SpillGpr(off) => {
            if matches!(ty, Type::Bool | Type::I32) {
                widen(code, ret);
            }
            put(code, mov_mr(slot(off), ret));
        }
        Reg::Fpr(f) => movapd_if(code, xmm(f), fp_ret),
        Reg::SpillFpr(off) => put(code, movsd_mx(slot(off), fp_ret)),
    }
}
