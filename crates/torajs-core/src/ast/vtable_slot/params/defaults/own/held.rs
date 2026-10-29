//! A held row's twin, and installing every row's edit.
//!
//! A required `m(flag: boolean)` over a base `m(flag: boolean = true)`
//! is entered through the carrier, and a call through the base that
//! leaves the argument out sends `undefined`, which a Bool slot cannot
//! spell. Only that entry needs the box, so the row keeps its typed
//! body and hands such a call on to a twin whose binding holds it:
//!
//! ```text
//! __cm_B__m(__this: B, __dflt_flag: __nullable(boolean)) {
//!   if (__dflt_flag === undefined) return __cmheld_B__m(__this, __dflt_flag);
//!   var flag: boolean = __dflt_flag as boolean;
//!   …
//! }
//! __cmheld_B__m(__this: B, __dflt_flag: __nullable(boolean)) {
//!   var flag: boolean = __dflt_flag as any;
//!   …
//! }
//! ```
//!
//! The twin is the row's body cloned under fresh ids. A row that
//! cannot hand its call on as it was made (one that suspends, or reads
//! `arguments`, whose count the handed-on call would change) gets no
//! twin (`super::pad::arrival`).

use std::collections::HashMap;

use super::super::super::super::super::apply_args_materialize as materialize;
use super::super::super::super::super::clone_body::BodyCloner;
use super::super::super::super::super::clone_body_tables::migrate;
use super::super::super::super::super::{Ast, BinOp, Expr, Param, Stmt};
use super::RowEdit;

/// A twin to mint once the rows are installed.
struct Twin {
    name: String,
    params: Vec<Param>,
    type_params: Vec<String>,
    return_type: Option<String>,
    span: crate::lexer::Span,
    /// The row's body as it was before its guards went in, with the
    /// twin's own guards spliced into it.
    body: Vec<Stmt>,
}

/// Give each touched declaration its new parameters and its guards,
/// and each held one its twin.
pub(super) fn install(ast: &mut Ast, mut rows: HashMap<String, RowEdit>) {
    let held: Vec<String> = (rows.iter())
        .filter(|(_, e)| e.2.is_some())
        .map(|(n, _)| n.clone())
        .collect();
    for n in held {
        let Some(ps) = final_params(ast, &n, &rows[&n].0) else {
            continue;
        };
        let carriers = rows[&n].2.as_ref().map_or(Vec::new(), |t| t.0.clone());
        let fwd = forward(ast, &twin_name(&n), &ps, &carriers);
        rows.get_mut(&n).map(|e| e.1.splice(0..0, fwd));
    }
    let mut twins = Vec::new();
    install_in(&mut ast.stmts, &ast.exprs, &mut rows, &mut twins);
    for t in twins {
        mint(ast, t);
    }
}

fn twin_name(row: &str) -> String {
    format!("__cmheld_{}", row.strip_prefix("__cm_").unwrap_or(row))
}

/// The row's parameters once its edit is applied.
fn final_params(ast: &Ast, name: &str, edit: &[(usize, Param)]) -> Option<Vec<Param>> {
    let mut ps = super::super::super::super::super::toplevel_stmts_flat(ast)
        .into_iter()
        .find_map(|s| match s {
            Stmt::FnDecl {
                name: n, params, ..
            } if n == name => Some(params.clone()),
            _ => None,
        })?;
    for (pi, p) in edit {
        *ps.get_mut(*pi)? = p.clone();
    }
    Some(ps)
}

/// `if (<carrier> === undefined) return <twin>(…every parameter);`,
/// one per held carrier.
fn forward(ast: &mut Ast, twin: &str, ps: &[Param], carriers: &[String]) -> Vec<Stmt> {
    let mut out = Vec::with_capacity(carriers.len());
    for c in carriers {
        let callee = ast.add_expr(Expr::Ident(twin.to_string()));
        let args = (ps.iter())
            .map(|p| {
                let read = ast.add_expr(Expr::Ident(p.name.clone()));
                match p.is_rest {
                    true => ast.add_expr(Expr::Spread { expr: read }),
                    false => read,
                }
            })
            .collect();
        let call = ast.add_expr(Expr::Call { callee, args });
        let read = ast.add_expr(Expr::Ident(c.clone()));
        let undef = ast.add_expr(Expr::Ident("undefined".into()));
        let cond = ast.add_expr(Expr::BinOp {
            op: BinOp::Eq,
            left: read,
            right: undef,
        });
        out.push(Stmt::If {
            cond,
            then_branch: Box::new(Stmt::Return(Some(call))),
            else_branch: None,
        });
    }
    out
}

fn install_in(
    stmts: &mut [Stmt],
    exprs: &[Expr],
    rows: &mut HashMap<String, RowEdit>,
    twins: &mut Vec<Twin>,
) {
    for s in stmts {
        match s {
            Stmt::Multi(inner) => install_in(inner, exprs, rows, twins),
            Stmt::FnDecl {
                name,
                type_params,
                params,
                body,
                return_type,
                span,
                ..
            } => {
                let Some((ps, head, twin)) = rows.remove(name.as_str()) else {
                    continue;
                };
                for (pi, p) in ps {
                    params[pi] = p;
                }
                if let Some((_, twin_head)) = twin {
                    let mut held = body.clone();
                    materialize::splice_guards(&mut held, twin_head, 0, exprs);
                    twins.push(Twin {
                        name: twin_name(name),
                        type_params: type_params.clone(),
                        params: params.clone(),
                        return_type: return_type.clone(),
                        span: *span,
                        body: held,
                    });
                }
                materialize::splice_guards(body, head, 0, exprs);
            }
            _ => {}
        }
    }
}

/// The twin under fresh ids: every checker and desugar side table keys
/// on an expression's id, and two bodies sharing one would collide.
fn mint(ast: &mut Ast, t: Twin) {
    let mut cloner = BodyCloner::new(ast);
    let body = cloner.clone_stmts(&t.body);
    let params = (t.params.into_iter())
        .map(|p| Param {
            default: p.default.map(|d| cloner.clone_expr(d)),
            ..p
        })
        .collect();
    migrate(&mut cloner);
    ast.stmts.push(Stmt::FnDecl {
        name: t.name,
        type_params: t.type_params,
        params,
        return_type: t.return_type,
        body,
        is_generator: false,
        span: t.span,
    });
}
