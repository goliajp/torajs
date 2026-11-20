//! `yield* src` — §27.5.3.2 YieldExpression : yield * AssignmentExpression,
//! as the protocol a machine can run.
//!
//! The parser spells the delegation as a yield-bearing `for…of` (a
//! `for await` in an async generator, whose loop variable it names in
//! `Ast::yieldstar_async_vars`; `emit_yieldstar_generic` /
//! `emit_yieldstar_expr_hoist`); the generator prep routes those loops
//! here instead of the loop protocol, whose shape is a loop's and not a
//! delegation's (a loop closes its iterator on a body throw and never
//! forwards `throw` / `return`). The async shape:
//!
//! ```text
//! let __gfam_N: any = (src as any)[Symbol.asyncIterator];   // GetMethod once
//! let __gfit_N: any = __gfam_N != null ? __gfam_N.call(src) : (src as any)[Symbol.iterator]();
//! let __ysn_N: any = __gfit_N.next;   // [[NextMethod]], read once
//! let __ysr_N: any = undefined;   // the value the outer next() sent in
//! let __ysk_N: number = 0;        // 0 next / 1 throw — how the last yield was resumed
//! while (true) {
//!   let __ysf_N: any = __ys_method(__gfit_N, __ysn_N, __ysk_N);   // next, or throw / return read now
//!   if (__ysf_N == null) {
//!     if (__ysk_N === 2) { return __ysr_N; }
//!     if (__ysk_N === 1) { <AsyncIteratorClose>; throw new TypeError(…) }
//!   }
//!   let __gfstep_N: any = yield new __AwaitMark(__agen_delegate_call(__gfit_N, __ysf_N, __ysr_N, __ysk_N, __gfam_N));
//!   if (!(__gfstep_N is an object)) throw new TypeError(…);
//!   if (__gfstep_N.done) { if (__ysk_N === 2) return __gfstep_N.value; <done target | a discarded local> = __gfstep_N.value; break; }
//!   const __ysv_N = __gfstep_N.value;   // IteratorValue: a throwing getter is the body's throw
//!   this.__ysres = 0;                   // suspended at the delegating yield
//!   try { yield __ysv_N; __ysk_N = this.__ysres; this.__ysres = -1; __ysr_N = this.__sent; }
//!   catch (__yse_N) { this.__ysres = -1; __ysk_N = 1; __ysr_N = __yse_N; }
//! }
//!
//! (`let v = yield e` — `Stmt::YieldInto` — DECLARES v, so the step's
//! yield sits at the body's own level and the resumption value is read
//! off the machine's `__sent` slot after a plain yield.)
//! ```
//!
//! What the spec's ordering tests read off the object: the
//! `@@asyncIterator` getter runs once; `next` is read once (the
//! iterator record's [[NextMethod]]) and called with ONE argument —
//! `undefined` first, then whatever the outer `next(v)` sent (the
//! machine hands it back through the delegating yield); the step is
//! awaited (`then` read and called with two functions) BEFORE `done`
//! and `value` are read, in that order; a step that is not an object
//! is a TypeError after the await. A `throw(e)` resumption (the
//! machine's throw at the yield, caught here) forwards to the inner
//! iterator's `throw` — read when needed — and a missing one closes
//! the iterator (`return` read and, if present, called and awaited)
//! before the TypeError. The async posture is decided by the
//! `@@asyncIterator` probe as before (a class instance's folded member
//! is invisible to a symbol read, so such an iterator keeps the
//! `it.next(v)` spelling and the step-result posture — `__agen_delegate_call`).
//!
//! A `return(v)` resumption (§27.5.3.2 step 7.c): the machine's
//! `return()` sees `this.__ysres === 0` (set just before the delegating
//! yield, and set to -1 as soon as it resumes) and resumes that yield
//! as a next(v) with `this.__ysres` raised to 2; the loop reads the kind
//! after the yield and takes the return arm — the inner `return`, read when needed, is
//! called with v (already awaited by the driver, AwaitReturn) and its
//! done step's value completes the outer generator; a missing `return`
//! completes it with v.
//!
//! A SYNC generator (generatorKind sync) runs the same loop without
//! the awaits: the iterator is `src[@@iterator]()`, and the round up to
//! the checked step is one `__ys_step(__gfit_N, __ysn_N, __ysr_N,
//! __ysk_N)` call (`helpers`, one copy per program), where a missing
//! `throw` closes the iterator with `__gfor_close(it, false)` (§7.4.9 on
//! a normal completion: `return`'s throw and a non-object result
//! propagate) before the TypeError, and a missing `return` answers
//! `null`, which completes the generator with the received value. Its
//! `throw(e)` reaches the loop the way `return(v)` does: stashed in
//! `this.__ysx` under kind 1 and resumed as a next, so the yield needs
//! no try. The prep lifts `__ysres` / `__ysx` onto the machine only
//! when the body delegates. Left as it was: a sync `yield*` yields the
//! inner result's `value` under a fresh step (`GeneratorYield(innerResult)`
//! hands the object itself on).

mod helpers;

use super::desugar_generators_forof_step::symbol_index_expr;
use super::desugar_generators_yieldstar_ast::{
    assign_stmt, call_method, ident, is_null, let_any, member, not_null, not_object, this_field,
    type_error,
};
use super::{Ast, BinOp, Expr, ExprId, Stmt};
use crate::ast::type_ann::kw;
pub(super) use helpers::inject_yieldstar_helpers;

/// The delegation protocol for the for-of (`is_async`: for-await) loop
/// `var_name` over `src_ident` whose body is the parser's `yield <var>`.
pub(super) fn build_delegation_protocol(
    ast: &mut Ast,
    var_name: String,
    src_ident: String,
    n: usize,
    is_async: bool,
) -> Stmt {
    let names = Names {
        n,
        is_async,
        var_name,
        am: format!("__gfam_{n}"),
        it: format!("__gfit_{n}"),
        next_m: format!("__ysn_{n}"),
        recv: format!("__ysr_{n}"),
        kind: format!("__ysk_{n}"),
        step: format!("__gfstep_{n}"),
        err: format!("__yse_{n}"),
        callee: format!("__ysf_{n}"),
    };
    let Names {
        am,
        it,
        next_m,
        recv,
        kind,
        ..
    } = &names;

    let mut out: Vec<Stmt> = Vec::new();
    let sync_get = symbol_index_expr(ast, &src_ident, "iterator");
    let sync_call = ast.add_expr(Expr::Call {
        callee: sync_get,
        args: Vec::new(),
    });
    let it_init = if names.is_async {
        // let __gfam = src[@@asyncIterator]
        let am_probe = symbol_index_expr(ast, &src_ident, "asyncIterator");
        out.push(let_any(am, am_probe));
        // let __gfit = __gfam != null ? __gfam.call(src) : src[@@iterator]()
        let has_async = not_null(ast, am);
        let am_ref = ident(ast, am);
        let src_ref = ident(ast, &src_ident);
        let am_call = call_method(ast, am_ref, "call", vec![src_ref]);
        ast.add_expr(Expr::Ternary {
            cond: has_async,
            then_branch: am_call,
            else_branch: sync_call,
        })
    } else {
        sync_call
    };
    out.push(let_any(it, it_init));
    // §7.4.3 GetIteratorFromMethod step 3 — a non-object iterator is a
    // TypeError before `next` is read
    let not_obj = not_object(ast, it);
    let te = type_error(ast, "the delegated iterator is not an object");
    out.push(Stmt::If {
        cond: not_obj,
        then_branch: Box::new(Stmt::Throw(te)),
        else_branch: None,
    });
    // let __ysn = __gfit.next   ([[NextMethod]], read once)
    let next_read = member(ast, it, "next");
    out.push(let_any(next_m, next_read));
    let undef1 = ident(ast, "undefined");
    out.push(Stmt::LetDecl {
        mutable: true,
        name: recv.clone(),
        type_ann: Some(kw::any()),
        init: undef1,
        is_var: false,
    });
    let zero = ast.add_expr(Expr::Number(0.0));
    out.push(Stmt::LetDecl {
        mutable: true,
        name: kind.clone(),
        type_ann: Some(kw::number()),
        init: zero,
        is_var: false,
    });

    // while (true) { … }   (no try around it: `__ysres` marks the
    // delegating yield itself, so nothing needs undoing on the way out)
    let body = delegation_loop_body(ast, &names);
    let true_lit = ast.add_expr(Expr::Bool(true));
    out.push(Stmt::While {
        cond: true_lit,
        body: Box::new(Stmt::Block(body)),
    });
    Stmt::Multi(out)
}

/// The names one delegation's locals are spelled with (`_N` suffixed).
struct Names {
    n: usize,
    is_async: bool,
    var_name: String,
    am: String,
    it: String,
    next_m: String,
    recv: String,
    kind: String,
    step: String,
    err: String,
    callee: String,
}

/// One round of the delegation loop (module doc): pick this round's
/// method by how the last yield was resumed, call it through the
/// helper and await the step, check it, finish on `done`, yield its
/// value and record how the outer resumed.
fn delegation_loop_body(ast: &mut Ast, names: &Names) -> Vec<Stmt> {
    let Names {
        n,
        var_name,
        am,
        it,
        next_m,
        recv,
        kind,
        step,
        err,
        callee,
        ..
    } = names;
    let n = *n;
    let mut body: Vec<Stmt> = Vec::new();
    if names.is_async {
        // let __ysf = __ys_method(it, __ysn, __ysk);
        // if (__ysf == null) { if (__ysk === 2) return __ysr; if (__ysk === 1) { <close>; throw … } }
        let pick = helper_call(ast, helpers::METHOD_FN, &[it, next_m, kind]);
        body.push(let_any(callee, pick));
        let missing = is_null(ast, callee);
        let by_return = kind_is(ast, kind, 2.0);
        let recv_ref = ident(ast, recv);
        let by_throw = kind_is(ast, kind, 1.0);
        let close = close_then_type_error(ast, it, n);
        let arms = vec![
            Stmt::If {
                cond: by_return,
                then_branch: Box::new(Stmt::Return(Some(recv_ref))),
                else_branch: None,
            },
            Stmt::If {
                cond: by_throw,
                then_branch: Box::new(Stmt::Block(close)),
                else_branch: None,
            },
        ];
        body.push(Stmt::If {
            cond: missing,
            then_branch: Box::new(Stmt::Block(arms)),
            else_branch: None,
        });
        // let __gfstep = yield new __AwaitMark(__agen_delegate_call(it, fn, recv, kind, am));
        let mark = delegate_call(ast, it, callee, recv, kind, am);
        body.push(Stmt::YieldInto {
            var: step.clone(),
            type_ann: Some(kw::any()),
            value: mark,
        });
        // if (!(step is object)) throw new TypeError(...)
        let not_obj = not_object(ast, step);
        let te = type_error(ast, "delegated iterator step is not an object");
        body.push(Stmt::If {
            cond: not_obj,
            then_branch: Box::new(Stmt::Throw(te)),
            else_branch: None,
        });
    } else {
        // let __gfstep = __ys_step(it, __ysn, __ysr, __ysk);   (checked there)
        // if (__gfstep == null) return __ysr;   (a return with no inner `return`)
        let call = helper_call(ast, helpers::STEP_FN, &[it, next_m, recv, kind]);
        body.push(let_any(step, call));
        let no_step = is_null(ast, step);
        let recv_ref = ident(ast, recv);
        body.push(Stmt::If {
            cond: no_step,
            then_branch: Box::new(Stmt::Return(Some(recv_ref))),
            else_branch: None,
        });
    }
    // if (step.done) { if (__ysk === 2) return step.value; [target = step.value;] break; }
    let done_read = member(ast, step, "done");
    let done_by_return = kind_is(ast, kind, 2.0);
    let ret_value = member(ast, step, "value");
    let mut done_stmts = vec![Stmt::If {
        cond: done_by_return,
        then_branch: Box::new(Stmt::Return(Some(ret_value))),
        else_branch: None,
    }];
    // §27.5.3.2 7.a.vii — `IteratorValue(innerResult)` on a done step
    // runs the `value` getter whether or not anything receives it
    // (`yield-star-next-call-value-get-abrupt`: the getter throws and
    // that throw completes the generator); a statement-position
    // delegation reads it into a discarded local.
    let final_value = member(ast, step, "value");
    match ast.yieldstar_done_targets.get(var_name).cloned() {
        Some(target) => {
            let target_ref = ident(ast, &target);
            let assign = ast.add_expr(Expr::Assign {
                target: target_ref,
                value: final_value,
            });
            done_stmts.push(Stmt::Expr(assign));
        }
        None => done_stmts.push(let_any(&format!("__ysdv_{n}"), final_value)),
    }
    done_stmts.push(Stmt::Break(None));
    body.push(Stmt::If {
        cond: done_read,
        then_branch: Box::new(Stmt::Block(done_stmts)),
        else_branch: None,
    });
    // const __ysv = step.value;   (§27.6.3.9 IteratorValue — a throwing
    // `value` getter is the body's own throw, outside the try below)
    let value_tmp = format!("__ysv_{n}");
    let value_read0 = member(ast, step, "value");
    body.push(let_any(&value_tmp, value_read0));
    let value_read = ident(ast, &value_tmp);
    // this.__ysres = 0; yield __ysv; __ysk = this.__ysres; this.__ysres = -1;
    // (the machine's `return()` / sync `throw()` see the 0, raise it to the
    // resumption kind and resume the yield as a next)
    body.push(set_resume(ast, 0.0));
    let res = this_field(ast, super::desugar_generators_async::YS_RESUME_FIELD);
    let take_kind = assign_stmt(ast, kind, res);
    let mut resumed = vec![Stmt::Yield(value_read), take_kind, set_resume(ast, -1.0)];
    let sent = this_field(ast, "__sent");
    if !names.is_async {
        // __ysr = __ysk === 1 ? this.__ysx : this.__sent;
        let thrown = kind_is(ast, kind, 1.0);
        let err_v = this_field(ast, super::desugar_generators_async::YS_THROWN_FIELD);
        let pick = ast.add_expr(Expr::Ternary {
            cond: thrown,
            then_branch: err_v,
            else_branch: sent,
        });
        resumed.push(assign_stmt(ast, recv, pick));
        body.extend(resumed);
        return body;
    }
    // an async generator's throw resumption arrives as a throw at the
    // yield (its `throw()` is the driver's, which also rejects awaits):
    // try { <resumed>; __ysr = this.__sent; } catch (__yse) { this.__ysres = -1; __ysk = 1; __ysr = __yse; }
    resumed.push(assign_stmt(ast, recv, sent));
    let off = set_resume(ast, -1.0);
    let one2 = ast.add_expr(Expr::Number(1.0));
    let set_kind = assign_stmt(ast, kind, one2);
    let err_ref = ident(ast, err);
    let set_recv = assign_stmt(ast, recv, err_ref);
    body.push(Stmt::Try {
        body: resumed,
        had_catch: true,
        catch_param: Some(err.clone()),
        catch_type: Some(kw::any()),
        catch_body: vec![off, set_kind, set_recv],
        finally_body: None,
    });

    body
}

/// `[const __rt = it.return; if (__rt != null) { yield new
/// __AwaitMark(__rt.call(it)); } throw new TypeError(…)]` —
/// AsyncIteratorClose with a normal completion, then the TypeError
/// §27.5.3.2 step 7.b.vi throws for a missing `throw`.
fn close_then_type_error(ast: &mut Ast, it: &str, n: usize) -> Vec<Stmt> {
    let ret_m = format!("__ysrt_{n}");
    let ret_read = member(ast, it, "return");
    let mut v = vec![let_any(&ret_m, ret_read)];
    let has_ret = not_null(ast, &ret_m);
    let ret_ref = ident(ast, &ret_m);
    let it_ref = ident(ast, it);
    let ret_call = call_method(ast, ret_ref, "call", vec![it_ref]);
    let mark = super::desugar_generators_async::mint_await_mark(ast, ret_call);
    let awaited = format!("__ysrv_{n}");
    v.push(Stmt::If {
        cond: has_ret,
        then_branch: Box::new(Stmt::Block(vec![Stmt::YieldInto {
            var: awaited,
            type_ann: Some(kw::any()),
            value: mark,
        }])),
        else_branch: None,
    });
    let te = type_error(ast, "the delegated iterator does not have a throw method");
    v.push(Stmt::Throw(te));
    v
}

/// `yield new __AwaitMark(__agen_delegate_call(it, fn, recv, kind, am))`
/// as an expression assigned to the step (the yield rides a
/// `YieldInto` on the step's own name).
fn delegate_call(ast: &mut Ast, it: &str, f: &str, recv: &str, kind: &str, am: &str) -> ExprId {
    let helper = ident(ast, "__agen_delegate_call");
    let args = vec![
        ident(ast, it),
        ident(ast, f),
        ident(ast, recv),
        ident(ast, kind),
        ident(ast, am),
    ];
    let call = ast.add_expr(Expr::Call {
        callee: helper,
        args,
    });
    super::desugar_generators_async::mint_await_mark(ast, call)
}

/// `<helper>(args…)` — a call to one of the injected [`helpers`].
fn helper_call(ast: &mut Ast, helper: &str, args: &[&str]) -> ExprId {
    let callee = ident(ast, helper);
    let args = args.iter().map(|a| ident(ast, a)).collect();
    ast.add_expr(Expr::Call { callee, args })
}

/// `__ysk_N === k`.
fn kind_is(ast: &mut Ast, kind: &str, k: f64) -> ExprId {
    let left = ident(ast, kind);
    let right = ast.add_expr(Expr::Number(k));
    ast.add_expr(Expr::BinOp {
        op: BinOp::Eq,
        left,
        right,
    })
}

/// `this.__ysres = <v>;` — 0 at the delegating yield, -1 off it.
fn set_resume(ast: &mut Ast, v: f64) -> Stmt {
    let target = this_field(ast, super::desugar_generators_async::YS_RESUME_FIELD);
    let value = ast.add_expr(Expr::Number(v));
    Stmt::Expr(ast.add_expr(Expr::Assign { target, value }))
}
