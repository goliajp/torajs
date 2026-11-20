//! The memoized module evaluations an `import()` runs: a candidate's
//! `__dyn_eval_c<k>`, which the dispatcher's `.then` calls, and the
//! `__dyn_eval_m<j>` of each module below it that no static request
//! reaches ([`synth_module_evals`]). Split from
//! `dyn_import_dispatcher.rs` for the file budget.

use crate::ast::type_ann::kw;
use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};
use std::collections::HashMap;
use std::path::PathBuf;

pub(super) mod async_eval;
use async_eval::AsyncEval;

/// One candidate's module evaluation, memoized (§16.2.1.5.3 — a module
/// evaluates once; a later `import()` of one that threw rejects with
/// the same value, `[[EvaluationError]]`):
///
/// ```ts
/// const __dyn_memo_c<k>: any = { state: 0, err: undefined };  // 0 unevaluated / 1 evaluating / 2 threw / 3 done
/// function __dyn_eval_c<k>(): any {
///   if (__dyn_memo_c<k>.state === 0) {
///     __dyn_memo_c<k>.state = 1;
///     try { __dyn_eval_m<j>(); …; <the candidate's top-level statements>; __dyn_memo_c<k>.state = 3; }
///     catch (__e) { __dyn_memo_c<k>.state = 2; __dyn_memo_c<k>.err = __e; }
///   }
///   if (__dyn_memo_c<k>.state === 2) throw __dyn_memo_c<k>.err;
///   if (__dyn_memo_c<k>.state === 1) return undefined;
///   return __dyn_ns_c<k>;
/// }
/// ```
///
/// The namespace object is the top-level `__dyn_ns_c<k>` binding
/// (`namespace_objlit::materialize_pending_namespaces`), made at the
/// program's start like a static `import * as ns`. §16.2.1.10
/// GetModuleNamespace would make it at the first request; making it
/// earlier cannot be observed, as its fields are cells over the
/// exports, so it needs nothing from the body. Every `import()` of the
/// module answers that one object (§16.2.1.10 / §10.4.6).
///
/// The memo is one object rather than two top-level `let`s: a
/// `__`-spelled top-level binding is kept out of the global-write lane
/// by design, so a function assigning it is "assign to unknown ident";
/// a field write on a top-level `any` object needs no lane.
///
/// The candidate's DECLARATIONS still inject at the top level (the
/// namespace literal names them); the body holds its declaration-free
/// statements and, the switch on, the writes initializing its `let` /
/// `const` (`lib_walk::defer_init`) in source order. An asynchronous
/// one (`asyncm`: its body suspends, or a module below it does) runs
/// as `async_eval` lays out instead. Answers the function's name.
///
/// `answer` is what the function returns: the candidate's namespace
/// binding, or the alias the module's namespace object already exists
/// under (its static `import * as ns` binding,
/// `namespace_objlit::shared_object`), as §16.2.1.10
/// GetModuleNamespace is one object per module; for a CommonJS file the
/// object's snapshot field (`cjs::esm_import`).
///
/// `deps` is `None` with the import-time bodies off
/// (`dyn_body::DynBodies::enabled`): the function is then the one built
/// before them, with no re-entered state. Its done state is set either way: a deferred
/// namespace over the candidate reads the memo to tell it evaluating
/// (`defer_phase`). Otherwise `deps` names the evaluation functions of
/// the modules below the candidate that wait for an `import()` too, in
/// dependency post-order (`splice::candidate_deps`): they run first,
/// inside the candidate's own `try`, so a dependency's throw is the
/// candidate's `[[EvaluationError]]` as well (§16.2.1.5.3.1). A
/// candidate among them cycling back here finds this one evaluating
/// and returns at once.
pub(super) fn synth_eval_fn(
    ast: &mut Ast,
    out: &mut Vec<Stmt>,
    ns_name: &str,
    stmts: Vec<Stmt>,
    answer: ExprId,
    deps: Option<&[DepCall]>,
    asyncm: Option<&AsyncEval>,
) -> String {
    let suffix = ns_name.trim_start_matches("__dyn_ns_");
    let memo = Memo(format!("__dyn_memo_{suffix}"));
    let eval = format!("__dyn_eval_{suffix}");
    out.push(memo.decl(ast, asyncm.is_some()));
    if let Some(how) = asyncm {
        let calls = dep_calls(ast, deps.unwrap_or_default());
        async_eval::synth(ast, out, suffix, calls, stmts, how);
        return eval;
    }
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
    body.push(Stmt::Return(Some(answer)));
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
/// (`dyn_body::splits`), land at the top level. An asynchronous one
/// (`asyncm`) runs as `async_eval` lays out. Answers each
/// module's function name.
pub(super) fn synth_module_evals(
    ast: &mut Ast,
    out: &mut Vec<Stmt>,
    bodies: &[&(PathBuf, Vec<Stmt>)],
    asyncm: &HashMap<PathBuf, AsyncEval>,
) -> HashMap<PathBuf, String> {
    let mut names: HashMap<PathBuf, String> = HashMap::new();
    for (j, (path, stmts)) in bodies.iter().copied().enumerate() {
        if stmts.is_empty() {
            continue;
        }
        let memo = Memo(format!("__dyn_memo_m{j}"));
        let eval = format!("__dyn_eval_m{j}");
        let how = asyncm.get(path);
        out.push(memo.decl(ast, how.is_some()));
        if let Some(how) = how {
            let suffix = format!("m{j}");
            async_eval::synth(ast, out, &suffix, Vec::new(), stmts.clone(), how);
        } else {
            let body = memo.run_once(ast, stmts.clone());
            out.push(eval_fn(eval.clone(), body));
        }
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
        return_type: Some(kw::any()),
        body,
        is_generator: false,
        span: crate::lexer::Span { start: 0, end: 0 },
    }
}

/// One evaluation function's state object, by its binding name.
struct Memo(String);

impl Memo {
    /// `const <memo>: any = { state: 0, err: undefined };`, with
    /// `promise: undefined` for an asynchronous module.
    fn decl(&self, ast: &mut Ast, with_promise: bool) -> Stmt {
        let zero = ast.add_expr(Expr::Number(0.0));
        let undef = ast.add_expr(Expr::Ident("undefined".to_string()));
        let mut fields = vec![("state".into(), zero), ("err".into(), undef)];
        if with_promise {
            let undef = ast.add_expr(Expr::Ident("undefined".to_string()));
            fields.push(("promise".into(), undef));
        }
        let init = ast.add_expr(Expr::ObjectLit { fields });
        Stmt::LetDecl {
            mutable: false,
            name: self.0.clone(),
            type_ann: Some(kw::any()),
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
