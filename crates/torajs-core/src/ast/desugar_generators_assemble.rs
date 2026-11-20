//! State-machine assembly for the generator desugar — the
//! `while (true) { if (st==N) {arm} ... }` builder.
//!
//! RFC 20260802-generator-try-region C0 — verbatim move of
//! `build_state_machine_next_body` out of `desugar_generators.rs`
//! (491 LOC, touching the 500 hard limit) so the try-region
//! dispatch wrap (C1) has room to land here next to the assembly
//! it extends.

use super::{Ast, BinOp, Expr, Stmt};
use crate::ast::type_ann::kw;

/// Build the next()'s state-machine body: lower `gen_body` through
/// GenSm into `arms`, then assemble `[while(true) { if(state==0){arm0}
/// if(state==1){arm1} ... ; catch-all }, return {value:0,done:true}]`
/// as the two-stmt body. Caller wraps it into the ClassMethod.
///
/// RFC 20260802 — also returns the hoisted catch-param slots the SM
/// minted (extra class fields the driver appends to lifted_locals)
/// and two flags: whether exception regions exist (the driver picks
/// the injecting `throw()` shape only for region-bearing generators)
/// and — D3b — whether any finally region can take a `return()`
/// injection (the driver then picks the delegating `return()` shape).
/// When the SM recorded regions, the dispatch if-chain is wrapped in
/// the region-routing try/catch and the `throw()` injection prologue
/// + fields are added; region-free generators keep the exact pre-RFC
///   shape.
pub(super) fn build_state_machine_next_body(
    ast: &mut Ast,
    gen_body: Vec<Stmt>,
    yield_ty: &str,
    is_async_gen: bool,
    machine_class: &str,
) -> (Vec<Stmt>, Vec<(String, String)>, bool, bool) {
    // Build the state machine. Each arm is the body of one state in
    // an if-chain wrapped by `while (true) { ... }`. Yields close an
    // arm with `return {value:e, done:false}`; control-flow gotos
    // close with `state = N; continue;` and the `while(true)` loop
    // re-enters the if-chain at the new state.
    // Rotation 653 — whether the rewritten body spells the `__gself`
    // alias at all (`desugar_generators_rewrite::GEN_SELF_ALIAS`: a
    // function expression or object-literal method reading a lifted
    // local). Read before the state machine consumes the body; the
    // alias decl below is emitted only then. Unconditional (rotation
    // 636 → 652), every `next()` boxed `this` into an `any` local and
    // dropped it through the generic drop: +20% on
    // `generator-yield-100k` and the cycle collector plus every
    // family's drop linked into a program that never names them
    // (artifact 34 KB → 100 KB).
    let needs_self_alias = super::free_vars::free_vars_of_body(ast, &[], &gen_body)
        .iter()
        .any(|n| n == super::desugar_generators_rewrite::GEN_SELF_ALIAS);
    let mut sm = super::desugar_generators_sm::GenSm::new(ast, yield_ty.to_string(), is_async_gen);
    sm.lower_seq(gen_body);
    // After the last body stmt, the natural exit is "done forever".
    let zero = crate::ast::desugar_generators_methods::completion_undefined(yield_ty);
    let zero_id = sm.ast.add_expr(zero);
    let done_lit = sm.ast.add_expr(Expr::Bool(true));
    let final_obj = sm.ast.add_expr(Expr::ObjectLit {
        fields: vec![("value".into(), zero_id), ("done".into(), done_lit)],
    });
    sm.cur_buf.push(Stmt::Return(Some(final_obj)));
    sm.flush_cur();
    let regions = std::mem::take(&mut sm.regions);
    let mut hoisted = std::mem::take(&mut sm.hoisted);

    // Assemble: while (true) { if (st==0){arm0} if (st==1){arm1} ... ; catch-all }
    let mut loop_body: Vec<Stmt> = Vec::new();
    for (i, arm_stmts) in sm.arms.iter().enumerate() {
        let i_lit = ast.add_expr(Expr::Number(i as f64));
        let st_ref = ast.add_expr(Expr::Ident(
            super::desugar_generators_sm::RESUME_LOCAL.into(),
        ));
        let cond = ast.add_expr(Expr::BinOp {
            op: BinOp::Eq,
            left: st_ref,
            right: i_lit,
        });
        loop_body.push(Stmt::If {
            cond,
            then_branch: Box::new(Stmt::Block(arm_stmts.clone())),
            else_branch: None,
        });
    }
    // Catch-all for any state past the last allocated arm (covers
    // unreachable dead-states from break/continue and any "fell off
    // the end" case that didn't return inside the if-chain).
    let zero_tail = crate::ast::desugar_generators_methods::completion_undefined(yield_ty);
    let zero_tail_id = ast.add_expr(zero_tail);
    let done_tail = ast.add_expr(Expr::Bool(true));
    let final_tail = ast.add_expr(Expr::ObjectLit {
        fields: vec![("value".into(), zero_tail_id), ("done".into(), done_tail)],
    });
    loop_body.push(Stmt::Return(Some(final_tail)));

    // RFC 20260802 — exception regions route a throw from any state
    // inside a try range to its catch-entry state. Region-bearing
    // generators also carry the `throw()` injection fields + prologue
    // (C2): `throw(err)` stashes err and re-enters `next()`, which
    // throws it at the suspended state so the region wrap can route
    // it to an enclosing catch.
    let has_regions = !regions.is_empty();
    let has_finally_ret = regions.iter().any(|r| r.ret.is_some());
    let mut inject_prologue: Vec<Stmt> = Vec::new();
    let loop_body = if has_regions {
        hoisted.push(("__inject".into(), kw::boolean()));
        hoisted.push(("__thrown".into(), kw::any()));
        if has_finally_ret {
            hoisted.push(("__ret_pending".into(), kw::boolean()));
            hoisted.push(("__ret_inj".into(), kw::any()));
        }
        inject_prologue =
            super::desugar_generators_sm_try::emit_inject_prologue(ast, has_finally_ret);
        super::desugar_generators_sm_try::wrap_dispatch_with_region_catch(
            ast, loop_body, &regions, yield_ty,
        )
    } else {
        loop_body
    };

    let true_lit = ast.add_expr(Expr::Bool(true));
    // Unreachable trailing return after the `while (true)` — the
    // typechecker's "all paths return" analysis doesn't infer that
    // a `cond=true` while never falls out, so without this the
    // function's tail path looks indeterminate. Cheap to emit, no
    // runtime cost (it is dead code).
    let zero_after = crate::ast::desugar_generators_methods::completion_undefined(yield_ty);
    let zero_after_id = ast.add_expr(zero_after);
    let done_after = ast.add_expr(Expr::Bool(true));
    let final_after = ast.add_expr(Expr::ObjectLit {
        fields: vec![("value".into(), zero_after_id), ("done".into(), done_after)],
    });
    // Prologue — take the resume label into a local and mark the
    // generator DEAD in the same breath (`-1`, the sentinel `return()`
    // and `throw()` already write). Only a yield writes the field back,
    // so ANY other way out of `next()` — running off the end, an early
    // `return`, a throw from the body or from anything it calls —
    // leaves the generator completed, per ES §27.5.1.2. See
    // `desugar_generators_sm::RESUME_LOCAL`.
    let this_read = ast.add_expr(Expr::This);
    let state_read = ast.add_expr(Expr::Member {
        obj: this_read,
        name: "__state".into(),
    });
    let seed_local = Stmt::LetDecl {
        mutable: true,
        name: super::desugar_generators_sm::RESUME_LOCAL.into(),
        type_ann: Some(kw::number()),
        init: state_read,
        is_var: false,
    };
    let this_kill = ast.add_expr(Expr::This);
    let state_kill = ast.add_expr(Expr::Member {
        obj: this_kill,
        name: "__state".into(),
    });
    let dead_lit = ast.add_expr(Expr::Number(-1.0));
    let kill = ast.add_expr(Expr::Assign {
        target: state_kill,
        value: dead_lit,
    });
    let mut body = vec![seed_local, Stmt::Expr(kill)];
    // The generator object as a METHOD LOCAL, for the function
    // expressions in the body whose `this` is their own (see
    // `desugar_generators_rewrite::GEN_SELF_ALIAS`). A local, not a
    // field: the closure lift captures it at the mint site like any
    // enclosing binding, which `this.<field>` cannot be from there.
    // Only when the body spells it (rotation 653, see above). Typed as
    // the machine, so its field writes are the machine's own slots.
    if needs_self_alias {
        let self_read = ast.add_expr(Expr::This);
        body.push(Stmt::LetDecl {
            mutable: false,
            name: super::desugar_generators_rewrite::GEN_SELF_ALIAS.into(),
            type_ann: Some(machine_class.into()),
            init: self_read,
            is_var: false,
        });
    }
    body.extend(inject_prologue);
    // The dispatch loop carries the goto label: every SM goto is a
    // `continue __sm;`, which reaches the dispatch from any nesting
    // depth (see `desugar_generators_sm::DISPATCH_LABEL`).
    body.push(Stmt::Labeled {
        label: super::desugar_generators_sm::DISPATCH_LABEL.into(),
        body: Box::new(Stmt::While {
            cond: true_lit,
            body: Box::new(Stmt::Block(loop_body)),
        }),
    });
    body.push(Stmt::Return(Some(final_after)));
    (body, hoisted, has_regions, has_finally_ret)
}
