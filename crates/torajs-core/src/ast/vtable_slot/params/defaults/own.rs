//! Each row of a slot binds its OWN defaults.
//!
//! A typed default on a class method is supplied by the call site, and
//! a call through a slot is padded from the `__dispatch_` stub, whose
//! parameters are the base owner's. When an override declares a
//! different default, the receiver's row was entered with the base's
//! value (`const b: C = new D(); b.t()` bound C's 6 where D owes 13):
//! §10.2.11 evaluates a default in the function actually called.
//!
//! Where the rows disagree, the default moves into each row's body, on
//! a carrier the pad fills with `undefined`, and the body narrows it
//! back to the declared type:
//!
//! ```text
//! __cm_D__t(__this: D, __dflt_x: __undef(number) = undefined) {
//!   if (__dflt_x === undefined) __dflt_x = 13;
//!   let x: number = __dflt_x as number;
//!   …
//! }
//! ```
//!
//! The carrier is spelled as an optional parameter of the declared type
//! is (`__undef(T)`, padded with that slot's own absent value), so
//! call sites are still checked against `T`, `null` stays apart from
//! `undefined`, and the stub's slot takes the same spelling, so the
//! rows still agree. A row whose parameter is optional (`x?: T`)
//! already has that spelling and binds no default. A row whose
//! parameter is required where another row's has a default binds
//! none either: it is entered with the `undefined` the call site sent
//! (an override `t(x: number)` called as `b.t()` through a base whose
//! `t(x = 6)` it replaces sees `x` undefined), narrowed into the
//! declared type's own spelling of `undefined` (a Bool slot has none,
//! so that entry runs a held twin of the row, [`held`]). Rows whose defaults
//! agree keep the pad and their narrow parameters. A slot the rows'
//! shapes disagree about is the join's
//! ([`super::super::plan_one_root`]), and a default that may not move
//! leaves the slot as it was.
//!
//! The pass runs right after `materialize_expr_defaults`, while a
//! moved default is still an expression of the body it moves into: the
//! closure lift, the `var` hoist, the `arguments` object and the
//! generator desugar then see the guard as any other body statement
//! (an arrow default lifted first was no longer one the guard could
//! take, and the slot kept the base's arrow).

use std::collections::HashMap;

use super::super::super::super::apply_args::same_literal;
use super::super::super::super::apply_args_materialize as materialize;
use super::super::super::super::{Ast, Expr, ExprId, GEN_METHOD_PREFIX, Param, Stmt};
use super::super::split_rest;
use crate::ast::arguments_object_walkers::body_has_any_arguments_touch;
use crate::ast::type_ann::kw;
use bind::{Binds, build_row};
use pad::{arrival, stubs_by_method};

mod bind;
mod held;
mod pad;

/// Every top-level declaration's parameters, body and whether it is a
/// generator, by name.
type Table<'a> = HashMap<&'a str, (&'a [Param], &'a [Stmt], bool)>;

/// The parameters of the stub a call through a slot is padded from.
type Pad<'a> = Option<&'a [Param]>;

/// One row's touched parameters: `(index, the parameter, what its
/// body binds)`.
type RowMoves = Vec<(usize, Param, Binds)>;

/// One row's new parameters by index, the guards its body starts
/// with, and a held row's carriers with its twin's guards.
type RowEdit = (
    Vec<(usize, Param)>,
    Vec<Stmt>,
    Option<(Vec<String>, Vec<Stmt>)>,
);

/// Move the defaults a slot's rows disagree about into the rows.
pub fn move_disagreeing_defaults(ast: &mut Ast) {
    if ast.method_index.is_empty() {
        return;
    }
    let mut rows: HashMap<String, RowEdit> = HashMap::new();
    for (name, moves) in plan(ast) {
        rows.insert(name, build_row(ast, moves));
    }
    if !rows.is_empty() {
        held::install(ast, rows);
    }
}

fn table(ast: &Ast) -> Table<'_> {
    super::super::super::super::toplevel_stmts_flat(ast)
        .into_iter()
        .filter_map(|s| match s {
            Stmt::FnDecl {
                name,
                params,
                body,
                is_generator,
                ..
            } => Some((
                name.as_str(),
                (params.as_slice(), body.as_slice(), *is_generator),
            )),
            _ => None,
        })
        .collect()
}

/// Whether the row's call cannot be handed on unchanged: its body
/// suspends (a generator method's is the `function*` its forwarder
/// returns, `return __cm_gen_C__m(this, …)`), or reads `arguments`.
/// Scans the body, so only a row that would be held asks.
fn fixed(ast: &Ast, table: &Table<'_>, r: &str) -> bool {
    let (_, body, is_generator) = table[r];
    is_generator
        || ast.async_fns.contains(r)
        || ast.async_generator_fns.contains(r)
        || forwards_to_generator(ast, body)
        || body_has_any_arguments_touch(ast, body)
}

/// A generator method's forwarder ends in the call that makes its
/// generator object.
fn forwards_to_generator(ast: &Ast, body: &[Stmt]) -> bool {
    let Some(Stmt::Return(Some(e))) = body.last() else {
        return false;
    };
    let Expr::Call { callee, .. } = ast.get_expr(*e) else {
        return false;
    };
    matches!(ast.get_expr(*callee), Expr::Ident(n) if n.starts_with(GEN_METHOD_PREFIX))
}

/// Every row to touch, with the parameters it moves.
fn plan(ast: &Ast) -> Vec<(String, RowMoves)> {
    let table = table(ast);
    // only a method default the call site supplies can disagree
    let pads = table.iter().any(|(n, (ps, _, _))| {
        n.starts_with("__cm_")
            && ps
                .iter()
                .any(|p| p.default.is_some_and(|d| carries(ast, d)))
    });
    if !pads {
        return Vec::new();
    }
    let global_fns: Vec<String> = table.keys().map(|n| n.to_string()).collect();
    let stubs = stubs_by_method(&table);
    let mut out = Vec::new();
    for (m, by_root) in super::super::super::slot_groups_by_name(ast) {
        let mut roots: Vec<&String> = by_root.keys().collect();
        roots.sort();
        // the stub serves every root of the name; only a lone root owns it
        let stub_rows = stubs.get(m.as_str()).filter(|_| by_root.len() == 1);
        // what a call through the slot is padded with
        let pad = stub_rows.and_then(|s| user_params(&table, s.first()?));
        for root in roots {
            let rows = &by_root[root];
            let Some(moved) = plan_root(ast, &table, rows, &global_fns, pad) else {
                continue;
            };
            for r in rows.iter().chain(stub_rows.into_iter().flatten()) {
                out.push((r.clone(), row_moves(ast, &table, r, &moved, pad)));
            }
        }
    }
    out
}

/// One row's parameters at the `moved` positions; a stub binds none.
fn row_moves(ast: &Ast, table: &Table<'_>, r: &str, moved: &[usize], pad: Pad) -> RowMoves {
    let ps = user_params(table, r).unwrap_or(&[]);
    let stub = r.starts_with("__dispatch_");
    (moved.iter().filter_map(|&i| Some((i, ps.get(i)?))))
        .filter_map(|(i, p)| {
            let binds = match p.default {
                _ if stub => Binds::Spelling,
                None => arrival(ast, p, pad, i, || fixed(ast, table, r))?,
                Some(d) if carries(ast, d) => Binds::Default(d),
                Some(_) => Binds::Spelling,
            };
            Some((i + 1, p.clone(), binds))
        })
        .collect()
}

/// A declaration's parameters past its leading `__this`.
fn user_params<'a>(table: &Table<'a>, name: &str) -> Option<&'a [Param]> {
    let (ps, _, _) = *table.get(name)?;
    (ps.first()?.name == "__this").then(|| &ps[1..])
}

/// The positions to move, from the first the rows' defaults disagree
/// at up to a shared rest: each some row gives a default and whose
/// required rows can bind ([`arrival`]), when every default can move.
fn plan_root(
    ast: &Ast,
    table: &Table<'_>,
    rows: &[String],
    global_fns: &[String],
    pad: Pad,
) -> Option<Vec<usize>> {
    let lists: Vec<&[Param]> = rows
        .iter()
        .map(|r| user_params(table, r))
        .collect::<Option<_>>()?;
    let head = *lists.first()?;
    // a trailing rest every row shares stays where it is; only the
    // positions before it carry defaults
    let same_shape = |ps: &[Param]| {
        ps.len() == head.len()
            && (ps.iter().zip(head)).all(|(a, b)| a.is_rest == b.is_rest && same_ann(a, b))
    };
    if lists.len() < 2 || !lists.iter().all(|ps| same_shape(ps)) {
        return None;
    }
    let width = split_rest(head).0.len();
    let first = (0..width).find(|&i| {
        let d0 = head[i].default;
        lists.iter().any(|ps| !same_default(ast, ps[i].default, d0))
    })?;
    let mut moved = Vec::new();
    for i in first..width {
        let required: Vec<&String> = (rows.iter().zip(&lists))
            .filter_map(|(r, ps)| ps[i].default.is_none().then_some(r))
            .collect();
        let bound = |r: &&String| arrival(ast, &head[i], pad, i, || fixed(ast, table, r)).is_some();
        if required.len() == lists.len() || !required.iter().all(bound) {
            continue;
        }
        moved.push(i);
        for ps in &lists {
            if !ps[i].default.is_some_and(|d| carries(ast, d)) {
                continue;
            }
            let prior: Vec<String> = std::iter::once("__this".to_string())
                .chain(ps[..i].iter().map(|q| q.name.clone()))
                .collect();
            materialize::guardable_default(ast, &ps[i], global_fns, &prior)?;
        }
    }
    (!moved.is_empty()).then_some(moved)
}

/// Two rows' parameters agree on their type once both are carriers:
/// an optional `x?: T` is spelled `__undef(T)`, and which nullish
/// member a carrier admits does not set its type apart.
fn same_ann(a: &Param, b: &Param) -> bool {
    let key = |t: &str| crate::ast::type_ann::nullish::nullish_key(&carrier_ann(t));
    a.type_ann.as_deref().map(key) == b.type_ann.as_deref().map(key)
}

/// The carrier's spelling: an optional parameter of the declared type.
fn carrier_ann(t: &str) -> String {
    match t.trim() {
        kw::ANY => kw::any(),
        t => crate::ast::type_ann::nullish::add_nullish(t, crate::check::Nullish::Undefined),
    }
}

/// A default that binds a value: not the `undefined` a pad already
/// sends, nor an optional parameter's sentinel.
fn carries(ast: &Ast, d: ExprId) -> bool {
    !materialize::is_absent_default(ast, d)
}

fn same_default(ast: &Ast, a: Option<ExprId>, b: Option<ExprId>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x == y || same_literal(ast, x, y),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `class A { t(x: <ty> = a) }` + `class B extends A { t(x: <ty> = b) }`
    /// with the dispatcher stub the desugar mints for them.
    fn chain(ty: &str, a: f64, b: f64) -> Ast {
        let mut ast = Ast::default();
        ast.class_parents.insert("A".into(), None);
        ast.class_parents.insert("B".into(), Some("A".into()));
        ast.method_index.insert("t".into(), 0);
        for (name, v) in [("__cm_A__t", a), ("__cm_B__t", b), ("__dispatch_t", a)] {
            let d = ast.add_expr(Expr::Number(v));
            let param = |n: &str, t: &str, default| Param {
                name: n.into(),
                type_ann: Some(t.into()),
                default,
                is_rest: false,
            };
            ast.stmts.push(Stmt::FnDecl {
                name: name.into(),
                type_params: Vec::new(),
                params: vec![param("__this", "A", None), param("x", ty, Some(d))],
                return_type: Some("number".into()),
                body: Vec::new(),
                is_generator: false,
                span: crate::lexer::Span { start: 0, end: 0 },
            });
        }
        ast
    }

    fn shape(ast: &Ast, want: &str) -> (String, String, usize) {
        ast.stmts
            .iter()
            .find_map(|s| match s {
                Stmt::FnDecl {
                    name, params, body, ..
                } if name == want => Some((
                    params[1].name.clone(),
                    params[1].type_ann.clone().unwrap_or_default(),
                    body.len(),
                )),
                _ => None,
            })
            .expect("the declaration")
    }

    #[test]
    fn rows_that_disagree_bind_their_own_defaults() {
        let mut ast = chain("number", 6.0, 13.0);
        move_disagreeing_defaults(&mut ast);
        let carrier = ("__dflt_x".to_string(), "__undef(number)".to_string(), 2);
        assert_eq!(shape(&ast, "__cm_A__t"), carrier);
        assert_eq!(shape(&ast, "__cm_B__t"), carrier);
        // the stub only takes the slot's spelling; it never runs
        let stub = ("x".to_string(), "__undef(number)".to_string(), 0);
        assert_eq!(shape(&ast, "__dispatch_t"), stub);
    }

    #[test]
    fn a_pointer_shaped_carrier_keeps_its_type() {
        // a string slot is checked as a string at the call site and
        // padded with its own absent value, not widened to `any`
        let mut ast = chain("string", 6.0, 13.0);
        move_disagreeing_defaults(&mut ast);
        let carrier = ("__dflt_x".to_string(), "__undef(string)".to_string(), 2);
        assert_eq!(shape(&ast, "__cm_B__t"), carrier);
    }

    #[test]
    fn a_required_override_takes_what_arrived() {
        let mut ast = chain("number", 6.0, 13.0);
        // B's override drops the default: `t(x: number)`
        for s in &mut ast.stmts {
            if let Stmt::FnDecl { name, params, .. } = s
                && name == "__cm_B__t"
            {
                params[1].default = None;
            }
        }
        move_disagreeing_defaults(&mut ast);
        let guarded = ("__dflt_x".to_string(), "__undef(number)".to_string(), 2);
        assert_eq!(shape(&ast, "__cm_A__t"), guarded);
        // no guard, only the narrowing, and still a required parameter
        let narrowed = ("__dflt_x".to_string(), "__undef(number)".to_string(), 1);
        assert_eq!(shape(&ast, "__cm_B__t"), narrowed);
        let required = ast.stmts.iter().any(|s| {
            matches!(s, Stmt::FnDecl { name, params, .. }
                if name == "__cm_B__t" && params[1].default.is_none())
        });
        assert!(required);
    }

    #[test]
    fn a_required_boolean_override_hands_an_undefined_to_its_twin() {
        let mut ast = chain("boolean", 1.0, 0.0);
        for s in &mut ast.stmts {
            if let Stmt::FnDecl { name, params, .. } = s
                && name == "__cm_B__t"
            {
                params[1].default = None;
            }
        }
        move_disagreeing_defaults(&mut ast);
        // the row: the hand-on, then the typed narrowing
        let row = ("__dflt_x".to_string(), "__undef(boolean)".to_string(), 2);
        assert_eq!(shape(&ast, "__cm_B__t"), row);
        let hands_on = ast.stmts.iter().any(|s| {
            matches!(s, Stmt::FnDecl { name, body, .. }
                if name == "__cm_B__t" && matches!(&body[0], Stmt::If { then_branch, .. }
                    if matches!(**then_branch, Stmt::Return(Some(_)))))
        });
        assert!(hands_on);
        // the twin: only the binding that holds the box
        let twin = ("__dflt_x".to_string(), "__undef(boolean)".to_string(), 1);
        assert_eq!(shape(&ast, "__cmheld_B__t"), twin);
        // a defaulted row has no twin
        assert!(!ast.stmts.iter().any(|s| matches!(s,
            Stmt::FnDecl { name, .. } if name == "__cmheld_A__t")));
    }

    #[test]
    fn rows_that_agree_keep_the_pad() {
        let mut ast = chain("number", 6.0, 6.0);
        move_disagreeing_defaults(&mut ast);
        let kept = ("x".to_string(), "number".to_string(), 0);
        assert_eq!(shape(&ast, "__cm_A__t"), kept);
        assert_eq!(shape(&ast, "__cm_B__t"), kept);
    }
}
