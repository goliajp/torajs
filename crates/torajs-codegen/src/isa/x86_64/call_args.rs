//! The arguments of a call put where the convention passes them: under
//! System V (§3.2.3) integer-class ones in rdi, rsi, rdx, rcx, r8, r9,
//! doubles in xmm0-xmm7, each class counted on its own; under Microsoft
//! x64 the first four by position in rcx, rdx, r8, r9 or xmm0-xmm3. The
//! rest go in the outgoing area at the bottom of the frame, 8 bytes
//! each from above the home area (a sibling call's in the function's
//! own incoming slots instead).
//!
//! An argument whose class differs from the parameter's declared type
//! converts on the way, as on AArch64: a double into an integer
//! parameter truncates, saturating, NaN to 0; an integer into a double
//! parameter converts. A constant converts at compile time.
//!
//! An integer lane gets the argument's whole 64-bit register, which is
//! what the module's own functions read. A C callee expects more of
//! the caller: System V has a bool, i8 or i16 argument extended to 32
//! bits by the caller, and clang-built callees rely on it.
//!
//! Besides the lanes and the outgoing slots, only rax and the first and
//! third floating-point reserved scratch registers are written, and rcx
//! before any lane is: r11 stays free for the target of an indirect
//! call. Neither of those floating-point registers is an argument
//! register under any convention here.

use torajs_core::ssa::{Operand, Type};
use torajs_x86::{
    Gpr as X, Xmm, cvtsi2sd_xr, mov_mi32, mov_mr, movapd_xx, movsd_mx, xchg_rr, xorpd_xx,
};

use super::cast::trunc_sat;
use super::frame::put;
use super::operand::{
    FpScratch, LHS, RHS, const_word, gpr_in, is_f64, load_const, mov_if, movapd_if, slot, xmm_in,
};
use super::regs::{gpr, xmm};
use crate::isa::Isa;
use crate::linear_scan_lanes::{ArgLane, classify_lanes};
use crate::reg::Reg;
use crate::regalloc::Assignment;

/// Places `args`, stack slot `j` at `[rsp + base + 8j]`;
/// `param_types`, where known, are the callee's.
pub(super) fn pass<C: Isa>(
    code: &mut Vec<u8>,
    (args, base): (&[Operand], u32),
    alloc: &Assignment,
    param_types: Option<&[Type]>,
) {
    let fp: Vec<bool> = (args.iter().enumerate())
        .map(|(i, arg)| match param_types {
            Some(pt) if i < pt.len() => pt[i] == Type::F64,
            _ => is_f64(arg, alloc),
        })
        .collect();
    let lanes = classify_lanes::<C>(fp.iter().copied());
    // the stores read any home, an argument register included, before
    // the register lanes are written
    for ((arg, lane), &fp) in args.iter().zip(&lanes).zip(&fp) {
        if let ArgLane::Stack(j) = *lane {
            store::<C>(code, arg, base + j * 8, fp, alloc);
        }
    }
    let mut moves: Vec<Move> = (args.iter().zip(&lanes))
        .filter_map(|(arg, lane)| match *lane {
            ArgLane::Reg(dst) => Some(Move {
                dst,
                src: home(arg, alloc),
                arg,
            }),
            ArgLane::Stack(_) => None,
        })
        .collect();
    while !moves.is_empty() {
        let read_by_another = |i: usize| {
            let dst = Some(moves[i].dst);
            (moves.iter().enumerate()).any(|(j, m)| j != i && m.src == dst)
        };
        if let Some(i) = (0..moves.len()).find(|&i| !read_by_another(i)) {
            let m = moves.remove(i);
            place::<C>(code, &m, alloc);
            continue;
        }
        // every destination is still read: a cycle. A double one parks
        // a register in the result staging scratch; an integer one has a plain move, which an
        // exchange completes while handing the other register the
        // value its destination held
        if let Some(i) = moves.iter().position(|m| matches!(m.dst, Reg::Fpr(_))) {
            let Reg::Fpr(parked) = moves[i].dst else {
                unreachable!()
            };
            debug_assert!(moves.iter().all(|m| m.src != Some(Reg::Fpr(C::FSTAGE))));
            put(code, movapd_xx(xmm(C::FSTAGE), xmm(parked)));
            redirect::<C>(&mut moves, Reg::Fpr(parked), None);
            continue;
        }
        let i = (moves.iter())
            .position(|m| matches!(m.src, Some(Reg::Gpr(_))))
            .expect("an integer cycle reads a register");
        let m = moves.remove(i);
        let (Reg::Gpr(d), Some(Reg::Gpr(s))) = (m.dst, m.src) else {
            unreachable!()
        };
        put(code, xchg_rr(gpr(d), gpr(s)));
        redirect::<C>(&mut moves, Reg::Gpr(d), Some(Reg::Gpr(s)));
    }
}

/// One register-lane argument: `arg` into `dst`, read from `src` when
/// it lives in a register.
struct Move<'a> {
    dst: Reg,
    src: Option<Reg>,
    arg: &'a Operand,
}

fn home(arg: &Operand, alloc: &Assignment) -> Option<Reg> {
    match arg {
        Operand::Value(v) => match alloc.of(*v) {
            r @ (Reg::Gpr(_) | Reg::Fpr(_)) => Some(r),
            Reg::SpillGpr(_) | Reg::SpillFpr(_) => None,
        },
        _ => None,
    }
}

/// `a`'s value moved: to the park register when `b` is `None`, else
/// exchanged with `b`'s.
fn redirect<C: Isa>(moves: &mut [Move], a: Reg, b: Option<Reg>) {
    for m in moves.iter_mut() {
        m.src = match (m.src, b) {
            (Some(r), None) if r == a => Some(Reg::Fpr(C::FSTAGE)),
            (Some(r), Some(b)) if r == a => Some(b),
            (Some(r), Some(b)) if r == b => Some(a),
            (src, _) => src,
        };
    }
}

/// `m.arg` into its lane register.
fn place<C: Isa>(code: &mut Vec<u8>, m: &Move, alloc: &Assignment) {
    match (m.dst, m.src) {
        (Reg::Gpr(d), Some(Reg::Gpr(s))) => mov_if(code, gpr(d), gpr(s)),
        (Reg::Fpr(d), Some(Reg::Fpr(s))) => movapd_if(code, xmm(d), xmm(s)),
        (Reg::Gpr(d), Some(Reg::Fpr(s))) => trunc_sat(code, gpr(d), xmm(s), (LHS, LHS)),
        (Reg::Fpr(d), Some(Reg::Gpr(s))) => to_f64(code, xmm(d), gpr(s)),
        (Reg::Gpr(d), None) => int_into::<C>(code, gpr(d), m.arg, alloc),
        (Reg::Fpr(d), None) => f64_into(code, xmm(d), m.arg, alloc),
        other => unreachable!("a lane is a register: {other:?}"),
    }
}

/// `d = (f64) g`; the zeroing `xorpd` cuts `cvtsi2sd`'s dependence on
/// the old upper half of `d`.
fn to_f64(code: &mut Vec<u8>, d: Xmm, g: X) {
    put(code, xorpd_xx(d, d));
    put(code, cvtsi2sd_xr(d, g));
}

/// An integer lane `d` takes `arg`, which is in no register.
fn int_into<C: Isa>(code: &mut Vec<u8>, d: X, arg: &Operand, alloc: &Assignment) {
    match arg {
        Operand::ConstF64(c) => load_const(code, d, *c as i64),
        _ if is_f64(arg, alloc) => {
            let x = xmm_in(code, arg, C::FLHS, LHS, alloc);
            trunc_sat(code, d, x, (LHS, LHS));
        }
        _ => {
            let g = gpr_in(code, arg, d, alloc);
            mov_if(code, d, g);
        }
    }
}

/// A double lane `d` takes `arg`, which is in no register.
fn f64_into(code: &mut Vec<u8>, d: Xmm, arg: &Operand, alloc: &Assignment) {
    if let Some(c) = const_word(arg) {
        let x = xmm_in(code, &Operand::ConstF64(c as f64), d, LHS, alloc);
        movapd_if(code, d, x);
    } else if is_f64(arg, alloc) {
        let x = xmm_in(code, arg, d, LHS, alloc);
        movapd_if(code, d, x);
    } else {
        let g = gpr_in(code, arg, LHS, alloc);
        to_f64(code, d, g);
    }
}

/// `arg` into the stack slot at `[rsp + off]`, as a double when
/// `fp`.
fn store<C: Isa>(code: &mut Vec<u8>, arg: &Operand, off: u32, fp: bool, alloc: &Assignment) {
    let m = slot(off);
    if fp {
        let x = match arg {
            Operand::Value(_) if !is_f64(arg, alloc) => {
                let g = gpr_in(code, arg, LHS, alloc);
                to_f64(code, C::FLHS, g);
                C::FLHS
            }
            Operand::ConstF64(_) | Operand::Value(_) => xmm_in(code, arg, C::FLHS, LHS, alloc),
            _ => {
                let c = const_word(arg).expect("an integer-class operand") as f64;
                xmm_in(code, &Operand::ConstF64(c), C::FLHS, LHS, alloc)
            }
        };
        put(code, movsd_mx(m, x));
        return;
    }
    let c = match arg {
        Operand::ConstF64(c) => Some(*c as i64),
        _ => const_word(arg),
    };
    let g = if let Some(c) = c {
        if let Ok(c) = i32::try_from(c) {
            put(code, mov_mi32(m, c));
            return;
        }
        load_const(code, LHS, c);
        LHS
    } else if is_f64(arg, alloc) {
        // rcx is an argument register no lane has been written to yet
        let t = RHS;
        let x = xmm_in(code, arg, C::FLHS, LHS, alloc);
        trunc_sat(code, LHS, x, (t, t));
        LHS
    } else {
        gpr_in(code, arg, LHS, alloc)
    };
    put(code, mov_mr(m, g));
}
