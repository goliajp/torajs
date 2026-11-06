//! The incoming stack slots a function may overwrite: a sibling call
//! whose callee takes stack arguments (compile/sibcall.rs) stores them
//! in the slots its own caller filled, then jumps, as a C compiler's
//! sibling call does when the callee needs no more argument area than
//! the caller was given.
//!
//! That is sound only where every way in allocates every declared
//! slot, which a caller holding fewer arguments does not: the runtime
//! calls a user fn pointer with a fixed small count, and a closure
//! called through a narrower function type passes fewer and its
//! hidden argument count. So a function reuses its slots only when
//! nothing but the module's direct calls enter it, each passing at
//! least its parameter count: its address is never taken (a fn value,
//! a boxed entry, a table row), it is not `main`, a runtime helper
//! written in SSA, an owned tail copy or a kept function, and it has
//! no hidden argument count.
//!
//! Built only for a module where some function takes a stack
//! parameter; any other module pays one look at each signature.

use torajs_core::ssa::{Function, InstKind, Module, TAIL_COPY_PREFIX, Type};

use crate::isa::Isa;

const HIDDEN_ARGC: &str = "__torajs_argc";

/// The stack slots `f`'s parameters arrive in under `I`.
pub(super) fn own_slots<I: Isa>(f: &Function) -> u32 {
    stack_slots::<I>(
        f.params
            .iter()
            .map(|p| f.values[p.0 as usize].ty == Type::F64),
    )
}

/// How many stack slots a sequence of lanes takes, `true` for a
/// double: those past each class's registers
/// (`linear_scan_lanes::classify_lanes`).
pub(crate) fn stack_slots<I: Isa>(fp: impl Iterator<Item = bool>) -> u32 {
    let (mut ints, mut fps) = (0usize, 0usize);
    for is_fp in fp {
        *(if is_fp { &mut fps } else { &mut ints }) += 1;
    }
    (ints.saturating_sub(I::ARG.len()) + fps.saturating_sub(I::FP_ARG.len())) as u32
}

/// Per `FuncId`, the incoming stack slots the function may overwrite;
/// empty when no function takes a stack parameter.
pub(crate) fn of<I: Isa>(module: &Module) -> Vec<u32> {
    let funcs = &module.funcs;
    let mut slots: Vec<u32> = (funcs.iter())
        .map(|f| {
            if f.is_declaration() {
                0
            } else {
                own_slots::<I>(f)
            }
        })
        .collect();
    if slots.iter().all(|&n| n == 0) {
        return Vec::new();
    }
    for (i, f) in funcs.iter().enumerate() {
        let hidden_argc =
            (f.params.iter()).any(|p| f.values[p.0 as usize].name.as_deref() == Some(HIDDEN_ARGC));
        if f.name == "main"
            || f.name.starts_with("__torajs_")
            || f.name.starts_with(TAIL_COPY_PREFIX)
            || hidden_argc
        {
            slots[i] = 0;
        }
        for inst in f.blocks.iter().flat_map(|b| &b.insts) {
            match &inst.kind {
                InstKind::Call(g, args) if args.len() < funcs[g.0 as usize].params.len() => {
                    slots[g.0 as usize] = 0;
                }
                InstKind::FnAddr(g) | InstKind::BoxedEntryAddr(g) => slots[g.0 as usize] = 0,
                _ => {}
            }
        }
    }
    for g in super::throw_reg::table_rows(module).chain(module.kept_fns.iter().copied()) {
        slots[g.0 as usize] = 0;
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::of;
    use crate::isa::{Arm64, X86_64};
    use torajs_core::ssa::{FuncId, Function, InstKind, Module, Operand, Terminator, Type};

    const WIDE: FuncId = FuncId(0);

    /// `wide(i64 x 7) -> i64 { 0 }`, then a `main` whose body is `inst`
    /// built from `n` constant arguments.
    fn module(n: i64, inst: fn(Vec<Operand>) -> InstKind) -> Module {
        let mut wide = Function::new("wide", Type::I64);
        for i in 0..7 {
            wide.add_param(Type::I64, &format!("p{i}"));
        }
        let b = wide.add_block();
        wide.set_term(b, Terminator::Ret(Some(Operand::ConstI64(0))));
        let mut main = Function::new("main", Type::I64);
        let b = main.add_block();
        let args = (0..n).map(Operand::ConstI64).collect();
        let r = main.append_inst(b, inst(args), Type::I64, None);
        main.set_term(b, Terminator::Ret(Some(Operand::Value(r))));
        Module {
            funcs: vec![wide, main],
            ..Module::default()
        }
    }

    fn call(args: Vec<Operand>) -> InstKind {
        InstKind::Call(WIDE, args)
    }

    fn addr(_: Vec<Operand>) -> InstKind {
        InstKind::FnAddr(WIDE)
    }

    #[test]
    fn a_function_entered_by_full_direct_calls_may_overwrite_its_slots() {
        assert_eq!(of::<X86_64>(&module(7, call)), [1, 0]);
    }

    #[test]
    fn a_module_without_stack_parameters_builds_nothing() {
        assert!(of::<Arm64>(&module(7, call)).is_empty());
    }

    #[test]
    fn a_short_call_or_a_taken_address_keeps_the_slots() {
        assert_eq!(of::<X86_64>(&module(6, call)), [0, 0]);
        assert_eq!(of::<X86_64>(&module(0, addr)), [0, 0]);
    }

    #[test]
    fn a_hidden_argument_count_or_a_kept_function_keeps_the_slots() {
        let mut m = module(8, call);
        m.funcs[0].add_param(Type::I64, super::HIDDEN_ARGC);
        assert_eq!(of::<X86_64>(&m), [0, 0]);
        let mut m = module(7, call);
        m.kept_fns.push(WIDE);
        assert_eq!(of::<X86_64>(&m), [0, 0]);
    }
}
