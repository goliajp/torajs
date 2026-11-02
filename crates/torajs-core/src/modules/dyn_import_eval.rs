//! The memoized module evaluations an `import()` runs: a candidate's
//! `__dyn_eval_c<k>`, which the dispatcher's `.then` calls, and the
//! `__dyn_eval_m<j>` of each module below it that no static request
//! reaches ([`synth_module_evals`]). Split from
//! `dyn_import_dispatcher.rs` for the file budget.

use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};
use std::collections::HashMap;
use std::path::PathBuf;

/// One candidate's module evaluation, memoized (§16.2.1.5.3 — a module
/// evaluates once; a later `import()` of one that threw rejects with
/// the same value, `[[EvaluationError]]`):
///
/// ```ts
/// const __dyn_memo_c<k>: any = { state: 0, err: undefined, ns: undefined };  // 0 unevaluated / 1 evaluating / 2 threw / 3 done
/// function __dyn_eval_c<k>(): any {
///   if (__dyn_memo_c<k>.state === 0) {
///     __dyn_memo_c<k>.state = 1;
///     try { __dyn_eval_m<j>(); …; <the candidate's top-level statements>; __dyn_memo_c<k>.state = 3; }
///     catch (__e) { __dyn_memo_c<k>.state = 2; __dyn_memo_c<k>.err = __e; }
///   }
///   if (__dyn_memo_c<k>.state === 2) throw __dyn_memo_c<k>.err;
///   if (__dyn_memo_c<k>.state === 1) return undefined;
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
/// The candidate's DECLARATIONS still inject at the top level (the
/// namespace literal names them); the body holds its declaration-free
/// statements and, the switch on, the writes initializing its `let` /
/// `const` (`lib_walk::defer_init`) in source order. A body holding a
/// top-level `await` or `for await` is not hosted by a plain function
/// and keeps the drop (`dyn_body::runs_anything`). Answers the
/// function's name.
///
/// `shared` names the alias the module's namespace object already
/// exists under (its static `import * as ns` binding, or an earlier
/// candidate's `__dyn_ns_c<j>`): §16.2.1.5.3 GetModuleNamespace is one
/// object per module, so the memo takes that object — the top-level
/// binding read, or the earlier eval fn's answer — and no literal is
/// minted.
///
/// `deps` is `None` with the import-time bodies off
/// (`dyn_body::DynBodies::enabled`): the function is then the one built
/// before them — the body dropped only for a top-level `await`, no
/// re-entered state. Its done state is set either way: a deferred
/// namespace over the candidate reads the memo to tell it evaluating
/// (`defer_phase`). Otherwise `deps` names the evaluation functions of
/// the modules below the candidate that wait for an `import()` too, in
/// dependency post-order (`splice::candidate_deps`): they run first,
/// inside the candidate's own `try`, so a dependency's throw is the
/// candidate's `[[EvaluationError]]` as well (§16.2.1.5.3.1). A
/// candidate among them cycling back here finds this one evaluating
/// and returns at once — no namespace is built before the body ran.
pub(super) fn synth_eval_fn(
    ast: &mut Ast,
    out: &mut Vec<Stmt>,
    ns_name: &str,
    stmts: Vec<Stmt>,
    fields: Vec<(String, String)>,
    shared: Option<&str>,
    deps: Option<&[DepCall]>,
) -> String {
    let suffix = ns_name.trim_start_matches("__dyn_ns_");
    let memo = Memo(format!("__dyn_memo_{suffix}"));
    let eval = format!("__dyn_eval_{suffix}");
    let hosted = match deps {
        Some(_) => super::dyn_body::runs_anything(ast, &stmts),
        None => !stmts.iter().any(|s| crate::ast::stmt_has_await(ast, s)),
    };
    let stmts = if hosted { stmts } else { Vec::new() };
    out.push(memo.decl(ast, true));
    let mut run_body = dep_calls(ast, deps.unwrap_or_default());
    run_body.extend(stmts);
    let mut body = memo.run_once(ast, run_body);
    if deps.is_some() {
        // re-entered from a dependency cycle: the body has not finished
        let evaluating = memo.state_is(ast, 1.0);
        let undef_ret = ast.add_expr(Expr::Ident("undefined".to_string()));
        body.push(Stmt::If {
            cond: evaluating,
            then_branch: Box::new(Stmt::Return(Some(undef_ret))),
            else_branch: None,
        });
    }
    // if (memo.ns === undefined) { let <ns>: any = {…}; memo.ns = <ns>; }
    let ns_slot = memo.field(ast, "ns");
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
    let ns_store_target = memo.field(ast, "ns");
    bind.push(Stmt::Expr(ast.add_expr(Expr::Assign {
        target: ns_store_target,
        value: ns_value,
    })));
    body.push(Stmt::If {
        cond: unbound,
        then_branch: Box::new(Stmt::Block(bind)),
        else_branch: None,
    });
    let ns_read = memo.field(ast, "ns");
    body.push(Stmt::Return(Some(ns_read)));
    out.push(eval_fn(eval.clone(), body));
    eval
}

/// Per module only an `import()` reaches, the same memoized run
/// without a namespace:
///
/// ```ts
/// const __dyn_memo_m<j>: any = { state: 0, err: undefined };
/// function __dyn_eval_m<j>(): any {
///   if (__dyn_memo_m<j>.state === 0) {
///     __dyn_memo_m<j>.state = 1;
///     try { <the module's top-level statements>; __dyn_memo_m<j>.state = 3; }
///     catch (__e) { __dyn_memo_m<j>.state = 2; __dyn_memo_m<j>.err = __e; }
///   }
///   if (__dyn_memo_m<j>.state === 2) throw __dyn_memo_m<j>.err;
/// }
/// ```
///
/// A shared module therefore runs once whichever candidate gets to it
/// first, and every candidate above a module that threw rejects with
/// the same value. Its function declarations, the only ones it has
/// (`dyn_body::splits`), land at the top level. Answers each module's
/// function name.
pub(super) fn synth_module_evals<'a>(
    ast: &mut Ast,
    out: &mut Vec<Stmt>,
    bodies: impl Iterator<Item = &'a (PathBuf, Vec<Stmt>)>,
) -> HashMap<PathBuf, String> {
    let mut names: HashMap<PathBuf, String> = HashMap::new();
    for (j, (path, stmts)) in bodies.enumerate() {
        if !super::dyn_body::runs_anything(ast, stmts) {
            continue;
        }
        let memo = Memo(format!("__dyn_memo_m{j}"));
        let eval = format!("__dyn_eval_m{j}");
        out.push(memo.decl(ast, false));
        let body = memo.run_once(ast, stmts.clone());
        out.push(eval_fn(eval.clone(), body));
        names.insert(path.clone(), eval);
    }
    names
}

/// One module evaluation a candidate runs before its own body.
#[derive(Clone)]
pub(super) enum DepCall {
    /// A `__dyn_eval_m<j>` or another candidate's `__dyn_eval_c<k>`.
    Fn(String),
    /// A module an `import defer` group's walk collected, through its
    /// unit (`defer_phase::eval_call`): one evaluation whichever of the
    /// namespace read and the `import()` comes first.
    Waiting(usize),
}

fn dep_calls(ast: &mut Ast, deps: &[DepCall]) -> Vec<Stmt> {
    deps.iter()
        .map(|dep| {
            let call = match dep {
                DepCall::Fn(name) => {
                    let callee = ast.add_expr(Expr::Ident(name.clone()));
                    ast.add_expr(Expr::Call {
                        callee,
                        args: Vec::new(),
                    })
                }
                DepCall::Waiting(u) => super::defer_phase::eval_call(ast, *u, false),
            };
            Stmt::Expr(call)
        })
        .collect()
}

fn eval_fn(name: String, body: Vec<Stmt>) -> Stmt {
    Stmt::FnDecl {
        name,
        type_params: Vec::new(),
        params: Vec::new(),
        return_type: Some("any".to_string()),
        body,
        is_generator: false,
        span: crate::lexer::Span { start: 0, end: 0 },
    }
}

/// One evaluation function's state object, by its binding name.
struct Memo(String);

impl Memo {
    /// `const <memo>: any = { state: 0, err: undefined[, ns: undefined] };`
    fn decl(&self, ast: &mut Ast, with_ns: bool) -> Stmt {
        let zero = ast.add_expr(Expr::Number(0.0));
        let undef = ast.add_expr(Expr::Ident("undefined".to_string()));
        let mut fields = vec![("state".into(), zero), ("err".into(), undef)];
        if with_ns {
            let undef_ns = ast.add_expr(Expr::Ident("undefined".to_string()));
            fields.push(("ns".into(), undef_ns));
        }
        let init = ast.add_expr(Expr::ObjectLit { fields });
        Stmt::LetDecl {
            mutable: false,
            name: self.0.clone(),
            type_ann: Some("any".to_string()),
            init,
            is_var: false,
        }
    }

    fn field(&self, ast: &mut Ast, name: &str) -> ExprId {
        let obj = ast.add_expr(Expr::Ident(self.0.clone()));
        ast.add_expr(Expr::Member {
            obj,
            name: name.to_string(),
        })
    }

    fn set_state(&self, ast: &mut Ast, n: f64) -> Stmt {
        let target = self.field(ast, "state");
        let value = ast.add_expr(Expr::Number(n));
        Stmt::Expr(ast.add_expr(Expr::Assign { target, value }))
    }

    fn state_is(&self, ast: &mut Ast, n: f64) -> ExprId {
        let left = self.field(ast, "state");
        let right = ast.add_expr(Expr::Number(n));
        ast.add_expr(Expr::BinOp {
            op: BinOp::Eq,
            left,
            right,
        })
    }

    /// `if (state === 0) { state = 1; try { <run>; state = 3 } catch
    /// (__e) { state = 2; err = __e } } if (state === 2) throw err;`
    fn run_once(&self, ast: &mut Ast, mut run: Vec<Stmt>) -> Vec<Stmt> {
        let mark_running = self.set_state(ast, 1.0);
        run.push(self.set_state(ast, 3.0));
        let mark_threw = self.set_state(ast, 2.0);
        let err_target = self.field(ast, "err");
        let e_read = ast.add_expr(Expr::Ident("__e".to_string()));
        let store_err = Stmt::Expr(ast.add_expr(Expr::Assign {
            target: err_target,
            value: e_read,
        }));
        let attempt = Stmt::Try {
            body: run,
            had_catch: true,
            catch_param: Some("__e".to_string()),
            catch_type: None,
            catch_body: vec![mark_threw, store_err],
            finally_body: None,
        };
        let unevaluated = self.state_is(ast, 0.0);
        let threw = self.state_is(ast, 2.0);
        let err_read = self.field(ast, "err");
        vec![
            Stmt::If {
                cond: unevaluated,
                then_branch: Box::new(Stmt::Block(vec![mark_running, attempt])),
                else_branch: None,
            },
            Stmt::If {
                cond: threw,
                then_branch: Box::new(Stmt::Throw(err_read)),
                else_branch: None,
            },
        ]
    }
}
