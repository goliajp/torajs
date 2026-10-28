//! A moved parameter's carrier, and what each row binds from it at
//! the head of its body.

use super::super::super::super::super::apply_args_materialize as materialize;
use super::super::super::super::super::{Ast, Expr, ExprId, Param, Stmt};
use super::{RowEdit, RowMoves, carrier_ann};
use crate::parser::param_optional_default::implicit_optional_default;

/// What one row's moved parameter binds at the head of its body.
#[derive(Clone, Copy)]
pub(super) enum Binds {
    /// Its own default, when the carrier arrives `undefined`.
    Default(ExprId),
    /// Nothing: a required parameter takes whatever arrived,
    /// `undefined` included.
    Arrived,
    /// The pad's literal, when a required parameter's slot cannot
    /// spell the `undefined` that arrived (`super::pad::arrival`).
    Pad(bool),
    /// Nothing, and no narrowing: a stub never runs, and an optional
    /// parameter already reads as its carrier.
    Spelling,
}

/// One row's new parameters and the guards its body starts with, in
/// parameter order. A parameter without a default to bind (a stub's,
/// an optional one's) only takes the carrier's spelling.
pub(super) fn build_row(ast: &mut Ast, moves: RowMoves) -> RowEdit {
    let mut params = Vec::with_capacity(moves.len());
    let mut head: Vec<Stmt> = Vec::new();
    for (pi, mut p, binds) in moves {
        let ann = p.type_ann.clone().filter(|t| t.trim() != "any");
        let spelled = ann
            .as_deref()
            .map_or_else(|| "any".to_string(), carrier_ann);
        // a required parameter stays one: it counts toward the
        // method's `length` (the parameters before the first default
        // or rest)
        if !matches!(binds, Binds::Arrived | Binds::Pad(_)) {
            p.default = Some(implicit_optional_default(ast, Some(&spelled)));
        }
        p.type_ann = Some(spelled);
        match binds {
            Binds::Default(d) => bind_default(ast, &mut p, ann, Some(d), &mut head),
            Binds::Arrived => bind_default(ast, &mut p, ann, None, &mut head),
            Binds::Pad(b) => {
                let d = ast.add_expr(Expr::Bool(b));
                bind_default(ast, &mut p, ann, Some(d), &mut head)
            }
            Binds::Spelling => {}
        }
        params.push((pi, p));
    }
    (params, head)
}

/// Guard the carrier with the row's own default, if it has one, then
/// narrow it back to the declared type under the parameter's own
/// name. Without a default the narrowing keeps an `undefined` that
/// arrived (the cast of a `T | undefined` carrier is no conversion).
/// The narrowed binding is a `var`, as the parameter it stands for
/// may be redeclared by one (`var x;` in the body starts from the
/// value the parameter holds, §10.2.11).
fn bind_default(
    ast: &mut Ast,
    p: &mut Param,
    ann: Option<String>,
    d: Option<ExprId>,
    head: &mut Vec<Stmt>,
) {
    let Some(t) = ann else {
        if let Some(d) = d {
            head.push(materialize::build_default_guard(ast, &p.name, d));
        }
        return;
    };
    let carrier = format!("__dflt_{}", p.name);
    let own = std::mem::replace(&mut p.name, carrier);
    if let Some(d) = d {
        head.push(materialize::build_default_guard(ast, &p.name, d));
    }
    let read = ast.add_expr(Expr::Ident(p.name.clone()));
    let init = ast.add_expr(Expr::As {
        expr: read,
        ty_ann: t.clone(),
    });
    head.push(Stmt::LetDecl {
        mutable: true,
        name: own,
        type_ann: Some(t),
        init,
        is_var: true,
    });
}
