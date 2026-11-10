//! `scan_call` — the `Expr::Call` arm of `ast_throw_info::scan_expr`.
//!
//! Split out from `ast_throw_info.rs` when that file reached the
//! 500-line limit. A pure relocation: the body below is the chunk-773
//! extraction moved verbatim, one directory level of visibility wider
//! so its single caller can still reach it.

use crate::ast::{Expr, ExprId};
use crate::ast_throw_info::Scan;

mod kernels;

/// `Expr::Call` arm of [`Scan::expr`] for the call `eid` — the
/// callee-shape dispatch deciding between named-target recording
/// and the conservative may-throw bit, plus the callback-argument
/// closure recording, the any-widened clone the call enters, and the
/// raises of its arguments' casts and entry tests.
pub(crate) fn scan_call(sc: &mut Scan<'_>, eid: ExprId, callee: ExprId, args: &[ExprId]) {
    let reflect_set = sc.reflect_set_call(callee, args);
    match sc.ast.get_expr(callee) {
        Expr::Ident(name) => scan_ident_callee(sc, callee, name, args),
        // IIFE: the callee closure is its
        // own lifted FnDecl; record the lifted name so the fixed-
        // point propagates its throw bit into this fn. Before this
        // arm the IIFE call fell out of the analysis entirely, so
        // a throw inside `(function () { throw x; })()` nested in
        // a named fn was swallowed at the caller's caller (the
        // caller's emit_throw_check was pruned as never-throwing).
        Expr::Closure { fn_name, .. } => sc.record(fn_name),
        // Chained call `f(0)(5)` / direct arrow-IIFE — the target
        // is statically unknown: conservative may-throw (mirrors
        // the fn-valued-binding rule in `scan_ident_callee`).
        Expr::Call { .. } | Expr::ArrowFn { .. } => {
            sc.direct = true;
        }
        // Method calls: many method lowerings bottom
        // out in runtime helpers that record pending throws
        // (kind-mismatch mutators / any_to_typed / JSON.parse /
        // index-assign OOB / any member dispatch — 68 in-body
        // throw-check sites across the lowerers). Mirroring each
        // dispatch condition here is unmaintainable and a missed
        // entry is a silent swallow, so the default flips to
        // may-throw with an exempt-list of known never-throwing
        // hot surfaces (an over-wide exempt entry is a swallow;
        // an over-narrow one is a single cold throw-check —
        // exemption is the safe direction). Pure-arithmetic hot
        // fns (fib / gcd / mandelbrot) have no method calls and
        // keep the never-throwing pruning.
        Expr::Member { obj, .. } => {
            let exempt = matches!(sc.ast.get_expr(*obj), Expr::Ident(n) if n == "console")
                || math_on_primitives(sc, callee, *obj, args);
            if !exempt {
                sc.direct = true;
            }
        }
        // `xs[i]()` / `a?.b()` — fn-valued targets that are
        // statically unknown, same conservatism as chained calls.
        Expr::Index { .. } | Expr::OptChain { .. } | Expr::OptIndex { .. } => {
            sc.direct = true;
        }
        // Every other callee shape (`(h as any)()`, `(c ? f : g)()`,
        // `(0, f)()`, `(f ?? g)()`) names no function this analysis
        // can follow, and calling a non-callable value throws a
        // TypeError (§7.3.14 Call), so it may throw.
        _ => {
            sc.direct = true;
        }
    }
    sc.expr(reflect_set.unwrap_or(callee));
    for a in args {
        // A closure literal passed as a
        // call argument is a callback the callee invokes
        // (stdlib protocols: replace / map / forEach / ...);
        // record its lifted FnDecl name so its throw bit
        // propagates into this fn. A callee that never
        // invokes it over-approximates by at most one
        // cold-path throw-check.
        if let Expr::Closure { fn_name, .. } = sc.ast.get_expr(*a) {
            sc.record(fn_name);
        }
        sc.expr(*a);
    }
    sc.direct |= sc.args_cast(callee, args) || sc.entry_test_raises(eid, args);
    sc.direct |= sc.args_reach_fn_cells(callee, args);
    if let Some(clone) = sc.live.widened_target(eid) {
        sc.record(clone);
    }
}

/// The `Expr::Ident` callee arm of [`scan_call`]: the named target is
/// recorded for the fixed point, and a callee that raises on its own
/// (an unresolvable name, an any-typed callee, a builtin, one of the
/// desugar's synthetic kernels) sets the may-throw bit.
fn scan_ident_callee(sc: &mut Scan<'_>, callee: ExprId, name: &str, args: &[ExprId]) {
    sc.record(name);
    // A callee that is an unresolvable / TDZ name raises at the
    // read (§6.2.5.5), and what the global object answers for
    // it goes through the any-call dispatch, whose non-callable
    // arm raises too (`ssa_lower_call::dispatch`). Without this
    // bit `function u() { hh() }` was judged never-throwing and
    // its caller's catch never ran (rotation 639).
    if crate::ast_throw_info::ident_read_raises(sc.ast, callee) {
        sc.direct = true;
    }
    // A call through an `any`-typed callee is the runtime
    // any-call dispatch (`ssa_lower_any_call`): the value may
    // not be callable (TypeError), and whatever it is may
    // throw. `function u() { hh() }` with `hh` an implicit
    // global was judged never-throwing (rotation 639).
    if matches!(sc.expr_types.get(&callee), Some(crate::check::Type::Any)) {
        sc.direct = true;
    }
    if kernels::builtin_global_raises(sc, name, args)
        || kernels::synthetic_kernel_raises(name, args)
    {
        sc.direct = true;
    }
    // bug-327 C2.5 — indirect call through a fn-valued
    // binding: the target is statically unknown, so the
    // fn must conservatively count as may-throw.
    if sc.fn_values.contains(name) {
        sc.direct = true;
    }
    // A generic call hands a null-able array argument to a bare
    // `Arr` parameter through a null guard at the call site
    // (`lower_call_terminal`'s retarget arm), which raises here,
    // in the caller.
    if args.iter().any(|a| {
        matches!(sc.expr_types.get(a), Some(crate::check::Type::Nullable(inner, _))
            if matches!(**inner, crate::check::Type::Array(_)))
            && sc.form(*a) != 0
    }) {
        sc.direct = true;
    }
}

/// `Math.<m>(…)` on the builtin namespace, every argument a number,
/// boolean or string: §21.3.2's functions only apply ToNumber /
/// ToUint32 to their arguments, which cannot raise on those three
/// (BigInt, Symbol and objects can, and stay out), and the lowering
/// calls the kernel with no check behind it. A program that writes
/// the static, or binds its own `Math`, is typed off the namespace —
/// the checker records the callee `Any` / the object as its own type —
/// so either spelling keeps the conservative bit.
fn math_on_primitives(sc: &Scan<'_>, callee: ExprId, obj: ExprId, args: &[ExprId]) -> bool {
    use crate::check::Type;
    matches!(sc.expr_types.get(&obj), Some(Type::Object("Math")))
        && !matches!(sc.expr_types.get(&callee), Some(Type::Any))
        && args.iter().all(|a| {
            matches!(
                sc.expr_types.get(a),
                Some(Type::Number | Type::Boolean | Type::String)
            )
        })
}

/// A spread over a source the checker does not type as
/// one of the static-iterable shapes runs the §7.4.2 iteration
/// protocol at runtime: `GetIterator` reads and calls
/// `[Symbol.iterator]`, then `next` — user code, any of which may
/// throw, and the lowering checks right after. A named fn whose only
/// raise was that one was pruned as never-throwing at its caller: `constructor()
/// { super(...bad) }` with a throwing `[Symbol.iterator]` unwound the
/// ctor body, the factory's check was elided, and `new C()` completed
/// as if nothing had happened (the test262
/// super/call-spread-err-*-itr-* family). Typed array / string / Map /
/// Set / iterator-cell sources walk their own lanes with no user code
/// in the loop and stay unmarked.
pub(crate) fn scan_spread(sc: &mut Scan<'_>, expr: ExprId) {
    use crate::check::Type;
    if !matches!(
        sc.expr_types.get(&expr),
        Some(
            Type::Array(_)
                | Type::String
                | Type::Map(..)
                | Type::Set
                | Type::MapIter(..)
                | Type::ArrIter
        )
    ) || sc.receiver_raises(expr)
    {
        sc.direct = true;
    }
    sc.expr(expr);
}

impl Scan<'_> {
    pub(crate) fn record(&mut self, name: &str) {
        if !self.called.iter().any(|c| c == name) {
            self.called.push(name.to_string());
        }
    }
}
