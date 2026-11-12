//! Dynamic-import (§13.3.10) dispatcher synthesis — the runtime half
//! of [`super::dyn_import`]: the `__torajs_dyn_import` FnDecl that
//! matches a specifier against the candidate table
//! ([`synth_dispatcher`]); the poison verdict it consults lives in
//! [`super::dyn_import_poison`]. Split from `dyn_import.rs` when it crossed
//! the file-size line (rotation 645); candidate collection stays
//! there.

use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt};
use std::collections::HashMap;

use super::dyn_import::{DISPATCHER_NAME, DynTarget};
use super::dyn_import_eval::async_eval::AsyncEval;
use super::dyn_import_eval::{DepCall, synth_eval_fn};
use super::dyn_import_options::{
    kind_is, push_json_request_arm, push_syntax_error_arm, push_unread_synthetic_arm,
    synth_options_check,
};
use super::dyn_import_poison::Poisoned;
use super::ns_tables::NsTables;

/// Synthesize the dispatcher FnDecl:
///
/// ```ts
/// function __torajs_dyn_import(__spec: any, __opts: any): any {
///   try {
///     const __s: any = String(__spec);
///     const __kind: any = __torajs_dyn_import_options(__opts);
///     if (__s === "<lit_t>" && __kind === "text") return …;  // read ahead
///     if (__kind === "text" || __kind === "bytes") throw new TypeError("…");
///     if (__s === "<lit_0>" && __kind === "json") throw new SyntaxError("…");
///     if (__s === "<lit_0>") return Promise.resolve(undefined).then(() => __dyn_eval_c0());
///     if (__s === "<lit_1>") throw new SyntaxError("…");  // its link fails
///     ...
///     throw new TypeError("Failed to resolve module specifier '" + __s + "'");
///   } catch (__e) {
///     return Promise.reject(__e);
///   }
/// }
/// ```
///
/// An asynchronous candidate's `.then` answers
/// `__torajs_dyn_settle(__dyn_eval_c<k>(), <ns>)` instead
/// (`dyn_import_eval::async_eval`): the returned promise is adopted, so the
/// import's promise settles with the module's evaluation.
///
/// The whole §13.3.10 abrupt surface funnels through ONE catch: a
/// throwing `toString` (step 7) and the miss TypeError both land in
/// `Promise.reject`, which is exactly IfAbruptRejectPromise. Each eval
/// fn answers the module's top-level namespace binding once the body
/// has run (`synth_eval_fn`).
///
/// The dispatcher plus, per loadable candidate, its evaluation
/// function and the state object that memoizes it
/// ([`synth_eval_fn`], which takes its `deps` from `deps`, `None` with
/// the import-time module bodies off); the caller splices all of them.
pub(super) fn synth_dispatcher(
    ast: &mut Ast,
    table: &[(String, DynTarget)],
    poisoned: &Poisoned,
    eval_bodies: &HashMap<String, Vec<Stmt>>,
    tables: &NsTables,
    deps: Option<&HashMap<String, Vec<DepCall>>>,
    asyncm: &HashMap<String, AsyncEval>,
) -> Vec<Stmt> {
    let mut out: Vec<Stmt> = Vec::new();
    let mut body: Vec<Stmt> = Vec::new();
    // const __s: any = String(__spec);
    let string_ident = ast.add_expr(Expr::Ident("String".to_string()));
    // §13.3.10 runs the intrinsic ToString — like the Promise idents
    // below, no `with` object may substitute these globals.
    ast.synth_global_refs.insert(string_ident);
    let spec_ident = ast.add_expr(Expr::Ident("__spec".to_string()));
    let s_init = ast.add_expr(Expr::Call {
        callee: string_ident,
        args: vec![spec_ident],
    });
    body.push(Stmt::LetDecl {
        mutable: false,
        name: "__s".to_string(),
        type_ann: Some("any".to_string()),
        init: s_init,
        is_var: false,
    });
    let (helper_fn, check) = synth_options_check(ast);
    out.extend(helper_fn);
    body.push(check);
    let mut evals: HashMap<&str, String> = HashMap::new();
    // the text and bytes arms lead the table; past them such a request
    // was not read ahead
    let mut unread_armed = false;
    // Per candidate: if (__s === "<lit>") return Promise.resolve(<ns>);
    for (lit, target) in table {
        if !unread_armed && !matches!(target, DynTarget::Synthetic { .. }) {
            push_unread_synthetic_arm(ast, &mut body);
            unread_armed = true;
        }
        let s_ref = ast.add_expr(Expr::Ident("__s".to_string()));
        let lit_expr = ast.add_expr(Expr::String(lit.clone().into()));
        let mut cond = ast.add_expr(Expr::BinOp {
            op: BinOp::Eq,
            left: s_ref,
            right: lit_expr,
        });
        let ns_name = match target {
            DynTarget::Synthetic { ns, kind } => {
                let asked = kind_is(ast, kind.type_name());
                cond = ast.add_expr(Expr::BinOp {
                    op: BinOp::LAnd,
                    left: cond,
                    right: asked,
                });
                ns
            }
            DynTarget::SyntaxError(reason) => {
                push_syntax_error_arm(ast, &mut body, cond, reason.clone());
                continue;
            }
            DynTarget::Namespace { ns, .. } if !poisoned.mints_eval(ns) => {
                push_syntax_error_arm(
                    ast,
                    &mut body,
                    cond,
                    format!(
                        "indirect exports of module '{lit}' do not resolve (circular, missing, or ambiguous)"
                    ),
                );
                continue;
            }
            DynTarget::Namespace { ns, json } => {
                if !json {
                    push_json_request_arm(ast, &mut body, lit);
                }
                ns
            }
        };
        let shared_alias =
            super::namespace_objlit::shared_object(&tables.dyn_ns_shared, poisoned, ns_name);
        let how = asyncm.get(ns_name.as_str());
        // two spellings of one module share its one memoized evaluation
        let eval_name = match evals.get(ns_name.as_str()) {
            Some(name) => name.clone(),
            None => {
                let stmts = eval_bodies
                    .get(ns_name.as_str())
                    .cloned()
                    .unwrap_or_default();
                let deps = deps.map(|d| d.get(ns_name.as_str()).map_or(&[][..], Vec::as_slice));
                let answer = eval_answer(ast, tables, shared_alias.unwrap_or(ns_name));
                let name = synth_eval_fn(ast, &mut out, ns_name, stmts, answer, deps, how);
                evals.insert(ns_name, name.clone());
                name
            }
        };
        let settle_ns = how.map(|_| shared_alias.unwrap_or(ns_name));
        let chained = eval_job(ast, eval_name, settle_ns);
        body.push(Stmt::If {
            cond,
            then_branch: Box::new(Stmt::Return(Some(chained))),
            else_branch: None,
        });
    }
    if !unread_armed {
        push_unread_synthetic_arm(ast, &mut body);
    }
    body.push(miss_throw(ast));
    out.push(dispatcher_decl(ast, body));
    out
}

/// What a candidate's evaluation answers: its module's namespace object
/// `object`, or, for a CommonJS file, the snapshot that object's field
/// holds (`cjs::esm_import`), which an import of the file binds too.
fn eval_answer(ast: &mut Ast, ns: &NsTables, object: &str) -> ExprId {
    let obj = ast.add_expr(Expr::Ident(object.to_string()));
    match ns.cjs_snapshot_field(object) {
        Some(field) => ast.add_expr(Expr::Member {
            obj,
            name: field.to_string(),
        }),
        None => obj,
    }
}

/// `Promise.resolve(undefined).then(() => <eval>())`: the module body
/// evaluates in a job (§16.2.1.5.3 runs it from HostLoadImportedModule's
/// continuation, never inside the `import()` expression), and a throw
/// there rejects the returned promise through the `.then`. With
/// `settle_ns` the evaluation answers its record and the thunk answers
/// `__torajs_dyn_settle(<eval>(), <ns>)` instead.
fn eval_job(ast: &mut Ast, eval_name: String, settle_ns: Option<&str>) -> ExprId {
    let promise_ident = ast.add_expr(Expr::Ident("Promise".to_string()));
    ast.synth_global_refs.insert(promise_ident);
    let resolve = ast.add_expr(Expr::Member {
        obj: promise_ident,
        name: "resolve".to_string(),
    });
    let undef = ast.add_expr(Expr::Ident("undefined".to_string()));
    let resolved = ast.add_expr(Expr::Call {
        callee: resolve,
        args: vec![undef],
    });
    let then = ast.add_expr(Expr::Member {
        obj: resolved,
        name: "then".to_string(),
    });
    let eval_ident = ast.add_expr(Expr::Ident(eval_name));
    let mut eval_call = ast.add_expr(Expr::Call {
        callee: eval_ident,
        args: Vec::new(),
    });
    if let Some(ns) = settle_ns {
        let ns = ast.add_expr(Expr::Ident(ns.to_string()));
        eval_call = super::dyn_import_eval::async_eval::settle(ast, eval_call, ns);
    }
    let thunk = ast.add_expr(Expr::ArrowFn {
        params: Vec::new(),
        return_type: Some("any".to_string()),
        body: vec![Stmt::Return(Some(eval_call))],
    });
    ast.add_expr(Expr::Call {
        callee: then,
        args: vec![thunk],
    })
}

fn miss_throw(ast: &mut Ast) -> Stmt {
    // throw new TypeError("Failed to resolve module specifier '" + __s + "'");
    let msg_head = ast.add_expr(Expr::String(
        "Failed to resolve module specifier '".to_string().into(),
    ));
    let s_ref = ast.add_expr(Expr::Ident("__s".to_string()));
    let head_concat = ast.add_expr(Expr::BinOp {
        op: BinOp::Add,
        left: msg_head,
        right: s_ref,
    });
    let msg_tail = ast.add_expr(Expr::String("'".to_string().into()));
    let msg = ast.add_expr(Expr::BinOp {
        op: BinOp::Add,
        left: head_concat,
        right: msg_tail,
    });
    let type_error = ast.add_intrinsic_new("TypeError", vec![msg]);
    Stmt::Throw(type_error)
}

/// The dispatcher FnDecl around its candidate arms: every abrupt
/// completion of `body` rejects the returned promise.
fn dispatcher_decl(ast: &mut Ast, body: Vec<Stmt>) -> Stmt {
    // catch (__e) { return Promise.reject(__e); }
    let promise_ident = ast.add_expr(Expr::Ident("Promise".to_string()));
    ast.synth_global_refs.insert(promise_ident);
    let reject = ast.add_expr(Expr::Member {
        obj: promise_ident,
        name: "reject".to_string(),
    });
    let e_ident = ast.add_expr(Expr::Ident("__e".to_string()));
    let rejected = ast.add_expr(Expr::Call {
        callee: reject,
        args: vec![e_ident],
    });
    let catch_body = vec![Stmt::Return(Some(rejected))];
    Stmt::FnDecl {
        name: DISPATCHER_NAME.to_string(),
        type_params: Vec::new(),
        params: vec![
            Param {
                name: "__spec".to_string(),
                type_ann: Some("any".to_string()),
                default: None,
                is_rest: false,
            },
            Param {
                name: "__opts".to_string(),
                type_ann: Some("any".to_string()),
                default: None,
                is_rest: false,
            },
        ],
        return_type: Some("any".to_string()),
        body: vec![Stmt::Try {
            body,
            had_catch: true,
            catch_param: Some("__e".to_string()),
            catch_type: None,
            catch_body,
            finally_body: None,
        }],
        is_generator: false,
        span: crate::lexer::Span { start: 0, end: 0 },
    }
}
