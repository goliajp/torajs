//! The functions that release their own stack arguments: a sibling
//! call whose callee takes more stack arguments than the function
//! making it may overwrite (compile/sibcall_slots.rs) has nowhere to
//! put them in a C convention, where the caller that allocated an
//! argument area releases it after the call. A callee that releases
//! its own (`ret n` on x86-64, as stdcall does; `add sp` before `ret`
//! on arm64) takes them in a frame
//! moved to just below the area the first caller of the chain
//! released, and returns straight to that caller with its stack
//! pointer where the caller expects it.
//!
//! Only a function such a call enters directly, which itself has a
//! call in tail position, releases its own: the recursion through it is
//! what must run in constant stack. Every way in other than the
//! module's direct calls (a fn value, a boxed entry, a table row, an
//! exported name, the runtime) keeps the C convention through an
//! entry in front of the body that calls it (isa/x86_64/pop.rs,
//! isa/arm64/pop.rs). It is not `main` or a runtime helper written in SSA, and every
//! direct call passes its full parameter count, so the area a call
//! allocates holds every slot it releases.
//!
//! A function that joins overwrites none of its incoming slots, so a
//! call in tail position it makes to a callee taking stack arguments
//! grows too and brings that callee in: the set is built to a fixed
//! point. A function stays out when joining would cost it a sibling
//! call the slot table already gives it (to a callee that stays out, or
//! through a fn pointer that may take stack arguments), and when its
//! area passes what `ret imm16` releases.
//!
//! Built only in a module where some function takes a stack parameter
//! and some call in tail position hands one more than its function
//! may overwrite; any other module pays nothing more than the slot
//! table's own pass.

use torajs_core::ssa::id_hash::HashMap;
use torajs_core::ssa::{Block, FuncId, Function, InstKind, Module};

use super::ModuleFacts;
use super::sibcall::{Target, tail_call};
use super::sibcall_slots::own_slots;
use crate::isa::Isa;

/// The most stack slots a function releases itself: `ret imm16` takes
/// at most 65535 bytes, and the area is the home area and `8n`, rounded
/// up to 16.
pub(crate) const fn max_slots<I: Isa>() -> u32 {
    ((u16::MAX as u32 & !15) - I::SHADOW_BYTES) / 8
}

/// A call in tail position: to a function, or through a fn pointer
/// with its argument count.
#[derive(Clone, Copy)]
enum Tail {
    Func(usize),
    Ptr(usize),
}

/// Per `FuncId`, the stack slots a function that releases its own
/// takes, else 0; empty when none does.
pub(crate) fn of<I: Isa>(module: &Module, facts: &ModuleFacts) -> Vec<u32> {
    // the slot table is empty exactly when no function takes a stack
    // parameter
    if facts.in_slots.is_empty() {
        return Vec::new();
    }
    let funcs = &module.funcs;
    let slots: Vec<u32> = (funcs.iter())
        .map(|g| {
            if g.is_declaration() {
                0
            } else {
                own_slots::<I>(g)
            }
        })
        .collect();
    let grows = |(i, f): (usize, &Function)| {
        f.blocks
            .iter()
            .any(|b| match b.insts.iter().rev().find(|i| is_call(&i.kind)) {
                Some(call) => matches!(&call.kind,
                    InstKind::Call(g, _) if slots[g.0 as usize] > facts.in_slots[i]),
                None => false,
            })
    };
    if !funcs.iter().enumerate().any(grows) {
        return Vec::new();
    }
    let tails: Vec<Vec<Tail>> = (funcs.iter().enumerate())
        .map(|(i, f)| tail_calls(f, i, facts))
        .collect();
    let out = kept_out::<I>(module, (&slots, &tails), facts);
    let mut pops = vec![0u32; funcs.len()];
    let mut grew = true;
    while grew {
        grew = false;
        for (i, ts) in tails.iter().enumerate() {
            let room = if pops[i] > 0 { 0 } else { facts.in_slots[i] };
            for &t in ts {
                if let Tail::Func(g) = t
                    && !out[g]
                    && pops[g] == 0
                    && slots[g] > room
                {
                    pops[g] = slots[g];
                    grew = true;
                }
            }
        }
    }
    if pops.iter().all(|&n| n == 0) {
        return Vec::new();
    }
    pops
}

/// Per `FuncId`, whether the function keeps the C convention whatever
/// calls it: it takes no stack slot or more than [`max_slots`], has no
/// call in tail position, is `main`, a runtime helper or a unit's entry,
/// some direct call passes it fewer than its parameters, or joining would cost it
/// a sibling call into its own incoming slots.
fn kept_out<I: Isa>(
    module: &Module,
    (slots, tails): (&[u32], &[Vec<Tail>]),
    facts: &ModuleFacts,
) -> Vec<bool> {
    let funcs = &module.funcs;
    let mut out: Vec<bool> = (funcs.iter().zip(slots).zip(tails))
        .map(|((f, &n), t)| {
            n == 0
                || n > max_slots::<I>()
                || t.is_empty()
                || f.name == "main"
                || f.name.starts_with("__torajs_")
        })
        .collect();
    for inst in funcs.iter().flat_map(|f| &f.blocks).flat_map(|b| &b.insts) {
        if let InstKind::Call(g, args) = &inst.kind
            && args.len() < funcs[g.0 as usize].params.len()
        {
            out[g.0 as usize] = true;
        }
    }
    // code compiled apart from a unit calls its entries by the C convention
    for g in &module.unit_entries {
        out[g.0 as usize] = true;
    }
    // a pointer call with no more arguments than either class has
    // registers takes no stack slot
    let regs = I::ARG.len().min(I::FP_ARG.len());
    let mut grew = true;
    while grew {
        grew = false;
        for (i, ts) in tails.iter().enumerate() {
            let room = facts.in_slots[i];
            let loses = |t: &Tail| match *t {
                Tail::Func(g) => out[g] && (1..=room).contains(&slots[g]),
                Tail::Ptr(args) => args > regs,
            };
            if !out[i] && room > 0 && ts.iter().any(loses) {
                out[i] = true;
                grew = true;
            }
        }
    }
    out
}

fn is_call(kind: &InstKind) -> bool {
    matches!(kind, InstKind::Call(..) | InstKind::CallIndirect(..))
}

/// The calls in tail position function `i` makes.
fn tail_calls(f: &Function, i: usize, facts: &ModuleFacts) -> Vec<Tail> {
    let by_id: HashMap<u32, &Block> = f.blocks.iter().map(|b| (b.id.0, b)).collect();
    let role = facts.throw_reg.role(FuncId(i as u32));
    (f.blocks.iter())
        .filter_map(|b| tail_call(f, b, &by_id, (facts, role), |_, _, _| true))
        .map(|s| match s.target {
            Target::Func(g) => Tail::Func(g.0 as usize),
            Target::Ptr(_) => Tail::Ptr(s.args.len()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::ModuleFacts;
    use crate::isa::{Arm64, Complete, X86_64};
    use torajs_core::ssa::{FuncId, Function, InstKind, Module, Operand, SigId, Terminator, Type};

    const WIDE: FuncId = FuncId(0);
    const BOXED: FuncId = FuncId(1);

    /// `wide(i64 x width) -> i64`, which returns a call through its
    /// first parameter when `tail`, else 0; and `boxed(p) -> i64 {
    /// return wide(p, 1, ...) }`, whose address is taken in `main` (so
    /// it may overwrite no incoming slot); `main` calls `wide` with
    /// `main_args` arguments.
    fn module_of(width: i64, tail: bool, main_args: i64) -> Module {
        let mut wide = Function::new("wide", Type::I64);
        let ps: Vec<_> = (0..width)
            .map(|i| wide.add_param(Type::I64, &format!("p{i}")))
            .collect();
        let b = wide.add_block();
        let ret = if tail {
            let call = InstKind::CallIndirect(
                torajs_core::ssa::IndirectTag::post_settle(),
                SigId(0),
                Operand::Value(ps[0]),
                Vec::new(),
            );
            Operand::Value(wide.append_inst(b, call, Type::I64, None))
        } else {
            Operand::ConstI64(0)
        };
        wide.set_term(b, Terminator::Ret(Some(ret)));
        let mut boxed = Function::new("boxed", Type::I64);
        let p = boxed.add_param(Type::I64, "p");
        let b = boxed.add_block();
        let mut args = vec![Operand::Value(p)];
        args.extend((1..width).map(Operand::ConstI64));
        let r = boxed.append_inst(
            b,
            InstKind::Call(torajs_core::ssa::CallTarget::post_settle(WIDE), args),
            Type::I64,
            None,
        );
        boxed.set_term(b, Terminator::Ret(Some(Operand::Value(r))));
        let mut main = Function::new("main", Type::I64);
        let b = main.add_block();
        main.append_inst(b, InstKind::FnAddr(BOXED), Type::Ptr, None);
        let args = (0..main_args).map(Operand::ConstI64).collect();
        let r = main.append_inst(
            b,
            InstKind::Call(torajs_core::ssa::CallTarget::post_settle(WIDE), args),
            Type::I64,
            None,
        );
        main.set_term(b, Terminator::Ret(Some(Operand::Value(r))));
        Module {
            funcs: vec![wide, boxed, main],
            signatures: vec![(Vec::new(), Type::I64)],
            ..Module::default()
        }
    }

    fn module(tail: bool, main_args: i64) -> Module {
        module_of(7, tail, main_args)
    }

    const F: FuncId = FuncId(0);
    const G: FuncId = FuncId(1);
    const H: FuncId = FuncId(2);

    /// `f(i64 x 7) { return g(...) }` and `g(i64 x 7) { return f(...) }`,
    /// each with one stack slot it may overwrite; `h(p) { return f(p,
    /// ...) }`, whose address `main` takes; `main` calls `g` with 6
    /// arguments when `short_g`.
    fn mutual(short_g: bool) -> Module {
        let seven = |name: &str, callee: FuncId| {
            let mut f = Function::new(name, Type::I64);
            let ps: Vec<_> = (0..7)
                .map(|i| Operand::Value(f.add_param(Type::I64, &format!("p{i}"))))
                .collect();
            let b = f.add_block();
            let r = f.append_inst(
                b,
                InstKind::Call(torajs_core::ssa::CallTarget::post_settle(callee), ps),
                Type::I64,
                None,
            );
            f.set_term(b, Terminator::Ret(Some(Operand::Value(r))));
            f
        };
        let mut h = Function::new("h", Type::I64);
        let p = h.add_param(Type::I64, "p");
        let b = h.add_block();
        let mut args = vec![Operand::Value(p)];
        args.extend((1..7).map(Operand::ConstI64));
        let r = h.append_inst(
            b,
            InstKind::Call(torajs_core::ssa::CallTarget::post_settle(F), args),
            Type::I64,
            None,
        );
        h.set_term(b, Terminator::Ret(Some(Operand::Value(r))));
        let mut main = Function::new("main", Type::I64);
        let b = main.add_block();
        main.append_inst(b, InstKind::FnAddr(H), Type::Ptr, None);
        if short_g {
            let args = (0..6).map(Operand::ConstI64).collect();
            main.append_inst(
                b,
                InstKind::Call(torajs_core::ssa::CallTarget::post_settle(G), args),
                Type::I64,
                None,
            );
        }
        main.set_term(b, Terminator::Ret(Some(Operand::ConstI64(0))));
        Module {
            funcs: vec![seven("f", G), seven("g", F), h, main],
            ..Module::default()
        }
    }

    fn pops<I: Complete>(m: &Module) -> Vec<u32> {
        I::module_facts(m).pops
    }

    #[test]
    fn a_tail_call_handing_more_stack_arguments_makes_its_callee_release_them() {
        assert_eq!(pops::<X86_64>(&module(true, 7)), [1, 0, 0]);
        let facts = X86_64::module_facts(&module(true, 7));
        assert_eq!(
            facts.in_slots,
            [0, 0, 0],
            "a releasing function reuses none"
        );
    }

    #[test]
    fn a_releasing_function_brings_in_the_callee_its_slots_no_longer_hold() {
        // h -> f grows; f joins and gives up its slot, so f -> g grows
        // and g joins as well: both still leave their frames
        let facts = X86_64::module_facts(&mutual(false));
        assert_eq!(facts.pops, [1, 1, 0, 0]);
        assert_eq!(facts.in_slots, [0, 0, 0, 0]);
    }

    #[test]
    fn a_function_whose_sibling_call_joining_would_cost_stays_out() {
        // g keeps the C convention (a short direct call), so f joining
        // would turn f -> g, a sibling call into f's own slot, into a
        // call
        let facts = X86_64::module_facts(&mutual(true));
        assert!(facts.pops.is_empty());
        assert_eq!(facts.in_slots[F.0 as usize], 1);
    }

    #[test]
    fn nothing_releases_its_own_without_a_tail_call() {
        assert!(pops::<X86_64>(&module(false, 7)).is_empty());
        assert!(pops::<Arm64>(&module_of(10, false, 10)).is_empty());
    }

    #[test]
    fn arm64_takes_in_a_function_other_ways_enter_too() {
        // arm64 passes eight integers in registers: `wide` takes two
        // stack slots, `boxed` none
        assert_eq!(pops::<Arm64>(&module_of(10, true, 10)), [2, 0, 0]);
        let mut m = module_of(10, true, 10);
        let b = m.funcs[2].blocks[0].id;
        m.funcs[2].append_inst(b, InstKind::FnAddr(WIDE), Type::Ptr, None);
        assert_eq!(pops::<Arm64>(&m), [2, 0, 0], "through its C entry");
        assert_eq!(pops::<X86_64>(&m), [4, 0, 0]);
        assert!(pops::<Arm64>(&module_of(10, true, 9)).is_empty());
    }

    #[test]
    fn a_short_direct_call_keeps_the_c_convention() {
        assert!(pops::<X86_64>(&module(true, 6)).is_empty());
    }

    #[test]
    fn an_area_past_what_ret_imm16_releases_keeps_the_c_convention() {
        let last = 6 + i64::from(super::max_slots::<X86_64>());
        assert_eq!(pops::<X86_64>(&module_of(last, true, last))[0], 8190);
        assert!(pops::<X86_64>(&module_of(last + 1, true, last + 1)).is_empty());
        // the home area takes four slots of what ret imm16 frees
        assert_eq!(super::max_slots::<crate::isa::X86_64Win64>(), 8186);
    }

    #[test]
    fn a_module_without_stack_parameters_builds_nothing() {
        let facts = ModuleFacts::default().with_pops::<X86_64>(&Module::default());
        assert!(facts.pops.is_empty());
    }
}
