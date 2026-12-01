//! The width of a call's result, for [`Analysis::width_of`].

use super::super::{Analysis, Scope, W};
use crate::ast::{Expr, ExprId};

impl Analysis<'_> {
    /// [`Self::width_of`]'s Call arm — monomorphised retargets read
    /// their Ret key; named fns and a class receiver's methods read
    /// `Ret(f)`; Math.* is libm-shaped f64; other member calls and
    /// indirect fn-value calls read through the container lattice.
    pub(super) fn width_of_call(
        &self,
        eid: ExprId,
        callee: ExprId,
        args: &[ExprId],
        scope: &Scope,
    ) -> W {
        if let Some(fs) = self.callee_rets(eid, callee) {
            return W::Num(fs.iter().map(|f| (self.keys.ret(f), false)).collect());
        }
        match self.ast.get_expr(callee) {
            // Math.* numeric intrinsics are libm-shaped f64
            // (same set the retired infer_arg_width flagged).
            // Other member calls read through the container
            // lattice (`xs.pop()` → the receiver's elem point,
            // `xs.reduce(cb)` → the callback's ret).
            // `s.charCodeAt(i)` answers NaN out of range (§22.1.3.2
            // step 5), so its slot has to be able to hold one — the
            // kernel's ABI is `f64` for exactly that reason. Matched
            // by method name without a receiver-type gate: f64 is
            // always a sound width for a Number, and a too-narrow
            // answer here is not a slow program but a broken build
            // (an FPR value reaching a GPR-only consumer).
            //
            // Under a guard that proves the index in range the NaN
            // answer is unreachable and the code unit is an integer;
            // the lowering reads the same proof and drops that arm
            // (`bounds_walk::char_code_in_bounds`).
            Expr::Member { name: m, .. } if m == "charCodeAt" => {
                if self.char_code_in_bounds(callee, args) {
                    W::Num(Vec::new())
                } else {
                    W::F64
                }
            }
            // §19.2.4 / §19.2.5 / §21.1.1 — the three global
            // functions that answer a Number. Same reasoning as
            // `charCodeAt` one line up, and the same failure when it
            // is missing: they all can answer NaN or a fraction, so
            // an integer slot cannot hold what they produce, and the
            // mismatch is not a slow program but a build that dies in
            // the register allocator ("materialize_operand_gpr called
            // on ValueId(N) holding Fpr").
            //
            // They fell through to the indirect-call arm below, which
            // has no key for a global and answered NotNum — invisible
            // until a binding carried an explicit `: number`, because
            // an unannotated one takes its width from the initializer
            // instead. `const n: number = Number(s); n < 5` did not
            // compile.
            //
            // Ordered AFTER the `fn_params` arm, so a user function
            // of the same name keeps its own return width.
            Expr::Ident(f) if f == "Number" || f == "parseFloat" || f == "parseInt" => W::F64,
            // the os, process and http kernels that answer a double (a load
            // average, a fractional uptime) keep it out of an integer slot
            Expr::Ident(f) if f == crate::ssa_lower_call_class_synth::os::NUMBER => W::F64,
            Expr::Ident(f) if f == crate::ssa_lower_call_class_synth::procx::NUMBER => W::F64,
            Expr::Ident(f) if crate::ssa_lower_call_class_synth::net::answers_number(f) => W::F64,
            Expr::Ident(f) if f == crate::ssa_lower_call_class_synth::fetch::ABORT => W::F64,
            Expr::Member { obj, name } | Expr::OptChain { obj, name } => {
                if let Expr::Ident(ns) = self.ast.get_expr(*obj)
                    && ns == "Math"
                {
                    W::F64
                } else if self.builtin_fn_answers_f64(callee, scope) {
                    W::F64
                } else if name == "valueOf"
                    && self.expr_types.get(obj) == Some(&crate::check::Type::Number)
                {
                    // §21.1.3.7: the receiver's own value
                    self.width_of(*obj, scope)
                } else if let Some((f, _)) = self.replayed_args(callee, args)
                    && let Some(k) = self.container_key_lookup(f, scope)
                {
                    // `f.call(t, ...)` / `f.apply(t, ...)` on an fn value
                    // answers what `f` returns, as a plain indirect call
                    W::Num(vec![(self.keys.field(k, "__ret"), false)])
                } else {
                    match self.container_key_lookup(eid, scope) {
                        Some(k) => W::Num(vec![(k, false)]),
                        None => W::NotNum,
                    }
                }
            }
            // F1 — indirect call through an fn value (local
            // fn-value slot or a chained call's ret): the
            // result reads the value's `__ret` projection,
            // which the flow unions glue onto the residents'
            // Ret keys.
            // `performance["now"]()`, `d["getTime"]()`
            _ if self.builtin_fn_answers_f64(callee, scope) => W::F64,
            _ => match self.container_key_lookup(callee, scope) {
                Some(k) => W::Num(vec![(self.keys.field(k, "__ret"), false)]),
                None => W::NotNum,
            },
        }
    }
}
