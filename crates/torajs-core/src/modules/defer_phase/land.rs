//! The statements a planned import defer program lands in front of the
//! injections, and the `import()` candidates that evaluate a waiting
//! module through its unit.

use std::collections::HashMap;

use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, Stmt};

use super::super::dyn_import_poison::Poisoned;
use super::super::graph::ModuleGraph;
use super::super::namespace_objlit::{namespace_objlit_expr, sorted_exports};
use super::super::ns_tables::NsTables;
use super::DeferState;
use super::foreign;
use super::helper::parse_helpers;
use super::plan::Plan;

/// Lands, in front of the injections: the helpers, then per unit its
/// status record and its evaluation function, every unit's `reach`
/// list, and per group the module's ordinary namespace object (moved
/// there from where the walk put it, or minted from the fields its first
/// walk recorded when the namespace request was filtered as a repeat)
/// and the importers' bindings. A deferred namespace exists before any
/// module evaluates, so a module may read it at its top level; the
/// object's fields over later declarations are cells that know their
/// dead zone (`ns_live_exports`).
///
/// A unit's function first evaluates the waiting modules its module
/// requests eagerly, in request order (§16.2.1.5.3.1 step 11; one
/// already evaluating is a cycle and is skipped, step 11.c.v), then
/// runs the module's statements.
///
/// A module whose body a poisoned `import()` candidate collected is
/// never evaluated through it: that candidate's link fails, as does the
/// link of every graph that reaches the module (`Poisoned::new`), and
/// the dispatcher mints no evaluation function or memo to name.
pub(in crate::modules) fn land_groups(
    ast: &mut Ast,
    injections: &mut Vec<Stmt>,
    d: &DeferState,
    plan: &Plan,
    graph: &ModuleGraph,
    ns: &NsTables,
    poisoned: &Poisoned,
) {
    if d.groups.is_empty() {
        return;
    }
    let dyn_owner = |p: &std::path::PathBuf| {
        d.dyn_owned
            .get(p)
            .filter(|alias| poisoned.mints_eval(alias))
    };
    let mut head = parse_helpers(ast);
    for (u, unit) in plan.units.iter().enumerate() {
        let mut body: Vec<Stmt> = Vec::new();
        match unit.waiting {
            // a module whose link fails never evaluates, and its body may
            // read an import binding that never materialized: its unit is
            // reached only from units that fail with it, or through an
            // alias that holds `undefined`; the initializing writes its
            // body holds never run
            Some(k) if poisoned.link_fails(&unit.path) => {
                super::super::dyn_import_poison::unrun(ast, &d.waiting[k].body);
            }
            None if unit.moved.is_none() => {
                if let Some(alias) = dyn_owner(&unit.path) {
                    body.push(Stmt::Expr(dyn_eval_call(ast, alias)));
                }
            }
            k => {
                for r in graph.eval_requests(&unit.path) {
                    if let Some(v) = plan.waiting_unit(r) {
                        body.push(Stmt::Expr(eval_call(ast, v, false)));
                    } else if let Some(alias) = dyn_owner(r) {
                        body.push(Stmt::Expr(dyn_eval_call(ast, alias)));
                    }
                }
                let own = match (k, unit.moved) {
                    (Some(k), _) => &d.waiting[k].body,
                    (None, i) => &plan.moved[i.expect("matched above")],
                };
                body.extend(own.iter().cloned());
            }
        }
        head.push(memo_decl(ast, &memo_name(u), unit.blocked));
        head.push(Stmt::FnDecl {
            name: body_name(u),
            type_params: Vec::new(),
            params: Vec::new(),
            return_type: Some(kw::void()),
            body,
            is_generator: false,
            span: crate::lexer::Span { start: 0, end: 0 },
        });
    }
    for (u, unit) in plan.units.iter().enumerate() {
        let items: Vec<_> = unit
            .reach
            .iter()
            .map(|&v| ident(ast, &memo_name(v)))
            .collect();
        let list = Expr::Array(items);
        head.push(set_memo(ast, &memo_name(u), "reach", list));
        // the candidates' memos exist once the dispatcher has landed;
        // none is evaluating before an `import()` runs
        for alias in unit.dyn_reach.iter().filter(|a| poisoned.mints_eval(a)) {
            let suffix = alias.trim_start_matches("__dyn_ns_");
            let reach = ident(ast, &memo_name(u));
            let reach = ast.add_expr(Expr::Member {
                obj: reach,
                name: "reach".to_string(),
            });
            let callee = ast.add_expr(Expr::Member {
                obj: reach,
                name: "push".to_string(),
            });
            let args = vec![ident(ast, &format!("__dyn_memo_{suffix}"))];
            injections.push(Stmt::Expr(ast.add_expr(Expr::Call { callee, args })));
        }
    }
    // a group whose module fails to link is imported only from modules
    // that fail with it and never evaluate, so nothing that runs reads
    // its namespace, and the fields its first walk recorded may name
    // bindings that never materialized: its importers' declarations
    // still land and name the binding, which holds `undefined`
    for g in &d.groups {
        let at = injections
            .iter()
            .position(|s| matches!(s, Stmt::LetDecl { name, .. } if *name == g.src));
        let walked = at.map(|i| injections.remove(i));
        let fails = poisoned.link_fails(&g.root);
        if !fails {
            let fields = ns.fields_by_path.get(&g.root);
            head.push(walked.unwrap_or_else(|| mint_src(ast, &g.src, fields)));
        }
        let u = plan.unit_of[&g.root];
        for alias in &g.aliases {
            let init = if fails {
                ident(ast, "undefined")
            } else if foreign::is_require(alias) {
                let eager = plan.waiting_unit(&g.root).is_none() && dyn_owner(&g.root).is_none();
                let tla = plan.asynchronous.contains(&g.root);
                foreign::require_record(ast, u, &g.src, foreign::RequireKind { eager, tla })
            } else if foreign::is_cjs(&g.root) {
                foreign::cjs_namespace(ast, u, &g.src, ns.fields_by_path.get(&g.root))
            } else {
                defer_ns_call(ast, u, &g.src)
            };
            head.push(any_const(alias, init));
        }
    }
    let require = d.aliases().any(|a| foreign::is_require(&a));
    let cjs = d.groups.iter().any(|g| foreign::is_cjs(&g.root));
    head.extend(foreign::parse_helpers(ast, require, cjs));
    injections.splice(0..0, head);
}

/// The `import()` candidates of a waiting module evaluate it through its
/// unit: an earlier read of a deferred namespace already ran it, and a
/// later one reads the same status (§16.2.1.5.3 — one evaluation, one
/// `[[EvaluationError]]`). A module pulled back to program start needs
/// nothing: it evaluated with the program.
pub(in crate::modules) fn link_dyn_candidates(
    ast: &mut Ast,
    plan: &Plan,
    dyn_roots: &[(std::path::PathBuf, String)],
    bodies: &HashMap<String, Vec<Stmt>>,
) -> HashMap<String, Vec<Stmt>> {
    let mut out = bodies.clone();
    for (path, alias) in dyn_roots {
        if let Some(u) = plan.waiting_unit(path) {
            let call = eval_call(ast, u, false);
            out.insert(alias.clone(), vec![Stmt::Expr(call)]);
        }
    }
    out
}

pub(super) fn memo_name(u: usize) -> String {
    format!("__defer_memo_{u}")
}

pub(super) fn body_name(u: usize) -> String {
    format!("__defer_body_{u}")
}

/// `__torajs_defer_eval(<memo>, <body>, <read>)`
pub(in crate::modules) fn eval_call(ast: &mut Ast, u: usize, read: bool) -> crate::ast::ExprId {
    let callee = ident(ast, "__torajs_defer_eval");
    let read = ast.add_expr(Expr::Bool(read));
    let args = vec![ident(ast, &memo_name(u)), ident(ast, &body_name(u)), read];
    ast.add_expr(Expr::Call { callee, args })
}

/// `__dyn_eval_<k>()` — an `import()` candidate's memoized evaluation
/// (`dyn_import_dispatcher::synth_eval_fn`), which throws the error it
/// stored.
fn dyn_eval_call(ast: &mut Ast, alias: &str) -> crate::ast::ExprId {
    let suffix = alias.trim_start_matches("__dyn_ns_");
    let callee = ident(ast, &format!("__dyn_eval_{suffix}"));
    ast.add_expr(Expr::Call {
        callee,
        args: Vec::new(),
    })
}

/// `let <src> = { … }` over the fields a module's first namespace walk
/// recorded (`NsTables::fields_by_path`).
fn mint_src(ast: &mut Ast, src: &str, fields: Option<&Vec<(String, String)>>) -> Stmt {
    let sorted = sorted_exports(fields.map_or(&[][..], Vec::as_slice));
    let init = namespace_objlit_expr(ast, &sorted);
    ast.namespace_bindings.insert(src.to_string(), sorted);
    Stmt::LetDecl {
        mutable: false,
        name: src.to_string(),
        type_ann: None,
        init,
        is_var: false,
    }
}

/// `<memo>.<field> = <value>;`
pub(super) fn set_memo(ast: &mut Ast, memo: &str, field: &str, value: Expr) -> Stmt {
    let obj = ident(ast, memo);
    let target = ast.add_expr(Expr::Member {
        obj,
        name: field.to_string(),
    });
    let value = ast.add_expr(value);
    Stmt::Expr(ast.add_expr(Expr::Assign { target, value }))
}

pub(super) fn ident(ast: &mut Ast, name: &str) -> crate::ast::ExprId {
    ast.add_expr(Expr::Ident(name.to_string()))
}

/// `const <memo>: any = { state: 0, err: undefined, ns: undefined,
/// blocked, reach: undefined };` — state 0 unevaluated, 1 evaluating,
/// 2 evaluated, 3 threw; `blocked` counts the module evaluations it
/// reaches that are running; `reach` is filled once every record exists.
fn memo_decl(ast: &mut Ast, memo: &str, blocked: u32) -> Stmt {
    let state = ast.add_expr(Expr::Number(0.0));
    let err = ident(ast, "undefined");
    let ns = ident(ast, "undefined");
    let blocked = ast.add_expr(Expr::Number(f64::from(blocked)));
    let reach = ident(ast, "undefined");
    let init = ast.add_expr(Expr::ObjectLit {
        fields: vec![
            ("state".into(), state),
            ("err".into(), err),
            ("ns".into(), ns),
            ("blocked".into(), blocked),
            ("reach".into(), reach),
        ],
    });
    Stmt::LetDecl {
        mutable: false,
        name: memo.to_string(),
        type_ann: Some(kw::any()),
        init,
        is_var: false,
    }
}

/// `__torajs_defer_ns(<memo>, <src>, <body>)`
fn defer_ns_call(ast: &mut Ast, u: usize, src: &str) -> crate::ast::ExprId {
    let callee = ident(ast, "__torajs_defer_ns");
    let args = vec![
        ident(ast, &memo_name(u)),
        ident(ast, src),
        ident(ast, &body_name(u)),
    ];
    ast.add_expr(Expr::Call { callee, args })
}

/// `const <alias>: any = <init>;`
fn any_const(alias: &str, init: crate::ast::ExprId) -> Stmt {
    Stmt::LetDecl {
        mutable: false,
        name: alias.to_string(),
        type_ann: Some(kw::any()),
        init,
        is_var: false,
    }
}
