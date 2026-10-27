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
//! __cm_D__t(__this: D, __dflt_x: __nullable(number) = undefined) {
//!   if (__dflt_x === undefined) __dflt_x = 13;
//!   let x: number = __dflt_x as number;
//!   …
//! }
//! ```
//!
//! The carrier is `__nullable(T)` where that slot holds `undefined` as
//! it is, `any` otherwise; the stub's slot takes the same spelling, so
//! the rows still agree. Rows whose defaults agree keep the pad and
//! their narrow parameters. A slot the rows' shapes already disagree
//! about is the join's ([`super::super::plan_one_root`]), and a default that
//! may not move, or a disagreeing position some row leaves without a
//! default, leaves the slot as it was.

use super::super::super::super::apply_args_materialize as materialize;
use super::super::super::super::{Ast, Expr, ExprId, Param, Stmt};
use super::super::split_rest;

/// Move the defaults a slot's rows disagree about into the rows.
pub(in super::super) fn move_disagreeing_defaults(ast: &mut Ast) {
    // only a method default the call site supplies can disagree
    let pads = |(n, ps, _): &(&String, &Vec<Param>, bool)| {
        n.starts_with("__cm_")
            && ps
                .iter()
                .any(|p| p.default.is_some_and(|d| carries(ast, d)))
    };
    if !decls(ast).any(|d| pads(&d)) {
        return;
    }
    let global_fns = super::toplevel_fn_names(ast);
    let global_fns = global_fns.as_slice();
    let names: Vec<String> = decls(ast).map(|(n, ..)| n.clone()).collect();
    let mut moves: Vec<(String, bool, Moves)> = Vec::new();
    for (m, by_root) in super::super::super::slot_groups_by_name(ast) {
        let mut roots: Vec<&String> = by_root.keys().collect();
        roots.sort();
        let stubs = super::super::super::dispatch_stub_names(names.iter(), &m);
        for root in roots {
            let rows = &by_root[root];
            let Some(first) = plan_root(ast, rows, global_fns) else {
                continue;
            };
            let width = user_params(ast, &rows[0]).map_or(0, <[Param]>::len);
            let members: Vec<&String> = (rows.iter())
                .chain(stubs.iter().filter(|_| by_root.len() == 1))
                .collect();
            // a generic declaration's clone checks the pad against the
            // carrier on its own terms and refuses `undefined` for a
            // `__nullable(number)` one; `any` holds it everywhere
            let generic = decls(ast).any(|(n, _, g)| g && members.contains(&n));
            for r in members {
                let ps = user_params(ast, r).unwrap_or(&[]);
                let stub = r.starts_with("__dispatch_");
                let row = (ps.iter().enumerate().take(width).skip(first))
                    .filter_map(|(i, p)| Some((i + 1, p.default.filter(|&d| carries(ast, d))?)))
                    .map(|(pi, d)| (pi, (!stub).then_some(d)))
                    .collect();
                moves.push((r.clone(), generic, row));
            }
        }
    }
    for (name, generic, row) in moves {
        move_row(ast, &name, generic, &row);
    }
}

/// `(parameter index, the default the body binds)` per moved parameter.
type Moves = Vec<(usize, Option<ExprId>)>;

/// Every top-level declaration: its name, its parameters, and whether
/// it is generic.
fn decls(ast: &Ast) -> impl Iterator<Item = (&String, &Vec<Param>, bool)> {
    super::super::super::super::toplevel_stmts_flat(ast)
        .into_iter()
        .filter_map(|s| match s {
            Stmt::FnDecl {
                name,
                params,
                type_params,
                ..
            } => Some((name, params, !type_params.is_empty())),
            _ => None,
        })
}

/// A declaration's parameters past its leading `__this`.
fn user_params<'a>(ast: &'a Ast, name: &str) -> Option<&'a [Param]> {
    let (_, ps, _) = decls(ast).find(|(n, ..)| *n == name)?;
    (ps.first()?.name == "__this").then(|| &ps[1..])
}

/// The first position the rows' defaults disagree at, when every
/// defaulted position from there on can move in every row.
fn plan_root(ast: &Ast, rows: &[String], global_fns: &[String]) -> Option<usize> {
    let lists: Vec<&[Param]> = rows
        .iter()
        .map(|r| user_params(ast, r))
        .collect::<Option<_>>()?;
    let head = *lists.first()?;
    let same_shape = |ps: &[Param]| {
        split_rest(ps).1.is_none()
            && ps.len() == head.len()
            && ps.iter().zip(head).all(|(a, b)| a.type_ann == b.type_ann)
    };
    if lists.len() < 2 || !lists.iter().all(|ps| same_shape(ps)) {
        return None;
    }
    let first = (0..head.len()).find(|&i| {
        let d0 = head[i].default;
        lists.iter().any(|ps| !same_default(ast, ps[i].default, d0))
    })?;
    for i in first..head.len() {
        if lists
            .iter()
            .all(|ps| ps[i].default.is_none_or(|d| !carries(ast, d)))
        {
            continue;
        }
        for ps in &lists {
            let prior: Vec<String> = std::iter::once("__this".to_string())
                .chain(ps[..i].iter().map(|q| q.name.clone()))
                .collect();
            materialize::guardable_default(ast, &ps[i], global_fns, &prior, true)?;
        }
    }
    Some(first)
}

/// A default that binds a value: not the `undefined` a pad already
/// sends, nor an optional parameter's sentinel.
fn carries(ast: &Ast, d: ExprId) -> bool {
    !materialize::is_absent_default(ast, d)
}

fn same_default(ast: &Ast, a: Option<ExprId>, b: Option<ExprId>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => {
            x == y || super::super::super::super::apply_args::same_literal(ast, x, y)
        }
        _ => false,
    }
}

/// Put one row's moved parameters on their carriers and bind their
/// defaults at the head of its body, in parameter order. A stub has no
/// defaults to bind and only takes the carriers' spelling.
fn move_row(ast: &mut Ast, name: &str, generic: bool, moves: &[(usize, Option<ExprId>)]) {
    let mut head: Vec<Stmt> = Vec::new();
    for &(pi, d) in moves {
        let undef = ast.add_expr(Expr::Ident("undefined".into()));
        let Some((params, _)) = decl_mut(&mut ast.stmts, name) else {
            return;
        };
        let p = &mut params[pi];
        let ann = p.type_ann.clone().filter(|t| t.trim() != "any");
        p.default = Some(undef);
        p.type_ann = Some(match ann.as_deref() {
            Some(t) if !generic && crate::ssa_lower_parse_type::nullable_inner_boxes(t) => {
                format!("__nullable({t})")
            }
            _ => "any".to_string(),
        });
        let Some(d) = d else {
            continue;
        };
        let own = p.name.clone();
        let carrier = match ann {
            Some(_) => format!("__dflt_{own}"),
            None => own.clone(),
        };
        p.name = carrier.clone();
        head.push(materialize::build_default_guard(ast, &carrier, d));
        if let Some(t) = ann {
            let read = ast.add_expr(Expr::Ident(carrier));
            let init = ast.add_expr(Expr::As {
                expr: read,
                ty_ann: t.clone(),
            });
            head.push(Stmt::LetDecl {
                mutable: true,
                name: own,
                type_ann: Some(t),
                init,
                is_var: false,
            });
        }
    }
    let exprs = std::mem::take(&mut ast.exprs);
    if let Some((_, body)) = decl_mut(&mut ast.stmts, name) {
        materialize::splice_guards(body, head, 0, &exprs);
    }
    ast.exprs = exprs;
}

fn decl_mut<'a>(
    stmts: &'a mut [Stmt],
    name: &str,
) -> Option<(&'a mut Vec<Param>, &'a mut Vec<Stmt>)> {
    for s in stmts {
        match s {
            Stmt::Multi(inner) => {
                if let Some(hit) = decl_mut(inner, name) {
                    return Some(hit);
                }
            }
            Stmt::FnDecl {
                name: n,
                params,
                body,
                ..
            } if n == name => return Some((params, body)),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `class A { t(x: number = a) }` + `class B extends A { t(x: number = b) }`
    /// with the dispatcher stub the desugar mints for them.
    fn chain(a: f64, b: f64) -> Ast {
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
                params: vec![param("__this", "A", None), param("x", "number", Some(d))],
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
        let mut ast = chain(6.0, 13.0);
        move_disagreeing_defaults(&mut ast);
        let carrier = ("__dflt_x".to_string(), "__nullable(number)".to_string(), 2);
        assert_eq!(shape(&ast, "__cm_A__t"), carrier);
        assert_eq!(shape(&ast, "__cm_B__t"), carrier);
        // the stub only takes the slot's spelling; it never runs
        let stub = ("x".to_string(), "__nullable(number)".to_string(), 0);
        assert_eq!(shape(&ast, "__dispatch_t"), stub);
    }

    #[test]
    fn rows_that_agree_keep_the_pad() {
        let mut ast = chain(6.0, 6.0);
        move_disagreeing_defaults(&mut ast);
        let kept = ("x".to_string(), "number".to_string(), 0);
        assert_eq!(shape(&ast, "__cm_A__t"), kept);
        assert_eq!(shape(&ast, "__cm_B__t"), kept);
    }
}
