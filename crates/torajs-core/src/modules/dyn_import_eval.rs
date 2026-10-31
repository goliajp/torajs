//! One dynamic-import candidate's memoized module evaluation — the
//! `__dyn_eval_c<k>` function the dispatcher's `.then` calls. Split
//! from `dyn_import_dispatcher.rs` for the file budget.

use crate::ast::{Ast, BinOp, Expr, Stmt};

/// One candidate's module evaluation, memoized (§16.2.1.5.3 — a module
/// evaluates once; a later `import()` of one that threw rejects with
/// the same value, `[[EvaluationError]]`):
///
/// ```ts
/// const __dyn_memo_c<k>: any = { state: 0, err: undefined, ns: undefined };  // 0 unevaluated / 1 done / 2 threw
/// function __dyn_eval_c<k>(): any {
///   if (__dyn_memo_c<k>.state === 0) {
///     __dyn_memo_c<k>.state = 1;
///     try { <the candidate's top-level statements> }
///     catch (__e) { __dyn_memo_c<k>.state = 2; __dyn_memo_c<k>.err = __e; }
///   }
///   if (__dyn_memo_c<k>.state === 2) throw __dyn_memo_c<k>.err;
///   if (__dyn_memo_c<k>.ns === undefined) {
///     let __dyn_ns_c<k>: any = { name1: local1, … };   // a `namespace_bindings` row: dynobj lane + module_ns_finalize
///     __dyn_memo_c<k>.ns = __dyn_ns_c<k>;
///   }
///   return __dyn_memo_c<k>.ns;
/// }
/// ```
///
/// The namespace is built AFTER the body ran because its fields are
/// value snapshots of the exports, and once per module (memoized on
/// the memo object) because every `import()` of a module answers the
/// same namespace object (§16.2.1.5.3 / §10.4.6). It is a `let` in
/// `namespace_bindings` like a static `import * as ns`, which is what
/// gives it the §10.4.6 exotic attributes.
///
/// The memo is one object rather than two top-level `let`s: a
/// `__`-spelled top-level binding is kept out of the global-write lane
/// by design, so a function assigning it is "assign to unknown ident";
/// a field write on a top-level `any` object needs no lane.
///
/// The candidate's DECLARATIONS still inject at the top level, eagerly
/// (the namespace literal names them; `dyn_import.rs`'s "candidates
/// are EAGER" boundary), so an initializer runs at program start and
/// only the declaration-free statements wait for the import — the
/// order between the two is the one deviation left. A body holding
/// a top-level `await` is not hosted by a plain function and keeps
/// the drop. Answers the function's name.
///
/// `shared` names the alias the module's namespace object already
/// exists under (its static `import * as ns` binding, or an earlier
/// candidate's `__dyn_ns_c<j>`): §16.2.1.5.3 GetModuleNamespace is one
/// object per module, so the memo takes that object — the top-level
/// binding read, or the earlier eval fn's answer — and no literal is
/// minted.
pub(super) fn synth_eval_fn(
    ast: &mut Ast,
    out: &mut Vec<Stmt>,
    ns_name: &str,
    stmts: Vec<Stmt>,
    fields: Vec<(String, String)>,
    shared: Option<&str>,
) -> String {
    let suffix = ns_name.trim_start_matches("__dyn_ns_");
    let memo = format!("__dyn_memo_{suffix}");
    let eval = format!("__dyn_eval_{suffix}");
    let stmts = if stmts.iter().any(|s| crate::ast::stmt_has_await(ast, s)) {
        Vec::new()
    } else {
        stmts
    };
    let zero = ast.add_expr(Expr::Number(0.0));
    let undef = ast.add_expr(Expr::Ident("undefined".to_string()));
    let undef_ns = ast.add_expr(Expr::Ident("undefined".to_string()));
    let memo_init = ast.add_expr(Expr::ObjectLit {
        fields: vec![
            ("state".into(), zero),
            ("err".into(), undef),
            ("ns".into(), undef_ns),
        ],
    });
    out.push(Stmt::LetDecl {
        mutable: false,
        name: memo.clone(),
        type_ann: Some("any".to_string()),
        init: memo_init,
        is_var: false,
    });
    let field = |ast: &mut Ast, name: &str| {
        let obj = ast.add_expr(Expr::Ident(memo.clone()));
        ast.add_expr(Expr::Member {
            obj,
            name: name.to_string(),
        })
    };
    let set_state = |ast: &mut Ast, n: f64| {
        let target = field(ast, "state");
        let value = ast.add_expr(Expr::Number(n));
        Stmt::Expr(ast.add_expr(Expr::Assign { target, value }))
    };
    let state_is = |ast: &mut Ast, n: f64| {
        let left = field(ast, "state");
        let right = ast.add_expr(Expr::Number(n));
        ast.add_expr(Expr::BinOp {
            op: BinOp::Eq,
            left,
            right,
        })
    };
    let mark_running = set_state(ast, 1.0);
    let mark_threw = set_state(ast, 2.0);
    let err_target = field(ast, "err");
    let e_read = ast.add_expr(Expr::Ident("__e".to_string()));
    let store_err = Stmt::Expr(ast.add_expr(Expr::Assign {
        target: err_target,
        value: e_read,
    }));
    let run = Stmt::Try {
        body: stmts,
        had_catch: true,
        catch_param: Some("__e".to_string()),
        catch_type: None,
        catch_body: vec![mark_threw, store_err],
        finally_body: None,
    };
    let unevaluated = state_is(ast, 0.0);
    let threw = state_is(ast, 2.0);
    let err_read = field(ast, "err");
    // if (memo.ns === undefined) { let <ns>: any = {…}; memo.ns = <ns>; }
    let ns_slot = field(ast, "ns");
    let undef_cmp = ast.add_expr(Expr::Ident("undefined".to_string()));
    let unbound = ast.add_expr(Expr::BinOp {
        op: BinOp::Eq,
        left: ns_slot,
        right: undef_cmp,
    });
    let mut bind: Vec<Stmt> = Vec::new();
    let ns_value = match shared {
        Some(earlier) => match earlier.strip_prefix("__dyn_ns_") {
            Some(earlier_suffix) => {
                let callee = ast.add_expr(Expr::Ident(format!("__dyn_eval_{earlier_suffix}")));
                ast.add_expr(Expr::Call {
                    callee,
                    args: Vec::new(),
                })
            }
            None => ast.add_expr(Expr::Ident(earlier.to_string())),
        },
        None => {
            let ns_lit = super::namespace_objlit::namespace_objlit_expr(ast, &fields);
            ast.namespace_bindings.insert(ns_name.to_string(), fields);
            bind.push(Stmt::LetDecl {
                mutable: false,
                name: ns_name.to_string(),
                type_ann: Some("any".to_string()),
                init: ns_lit,
                is_var: false,
            });
            ast.add_expr(Expr::Ident(ns_name.to_string()))
        }
    };
    let ns_store_target = field(ast, "ns");
    bind.push(Stmt::Expr(ast.add_expr(Expr::Assign {
        target: ns_store_target,
        value: ns_value,
    })));
    let ns_read = field(ast, "ns");
    out.push(Stmt::FnDecl {
        name: eval.clone(),
        type_params: Vec::new(),
        params: Vec::new(),
        return_type: Some("any".to_string()),
        body: vec![
            Stmt::If {
                cond: unevaluated,
                then_branch: Box::new(Stmt::Block(vec![mark_running, run])),
                else_branch: None,
            },
            Stmt::If {
                cond: threw,
                then_branch: Box::new(Stmt::Throw(err_read)),
                else_branch: None,
            },
            Stmt::If {
                cond: unbound,
                then_branch: Box::new(Stmt::Block(bind)),
                else_branch: None,
            },
            Stmt::Return(Some(ns_read)),
        ],
        is_generator: false,
        span: crate::lexer::Span { start: 0, end: 0 },
    });
    eval
}
