//! The shape matchers of the split-for-i rewrite (`sfi_pass`): the
//! canonical `for (let I = 0; I < X.length; I++)` head and the
//! `E.split(LIT)` initializer.

use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};

/// Returns Some((i_name, x_name)) if the Stmt is a canonical
/// `for (let mut I = 0; I < X.length; I = I + 1) BODY`. None on any
/// shape mismatch.
pub(super) fn for_i_x_length_match(ast: &Ast, s: &Stmt) -> Option<(String, String)> {
    let Stmt::For {
        init, cond, step, ..
    } = s
    else {
        return None;
    };
    // init: let mut I = 0
    let i_name = match init.as_deref() {
        Some(Stmt::LetDecl {
            mutable: true,
            name,
            init: init_eid,
            ..
        }) if is_zero_lit(ast, *init_eid) => name.clone(),
        _ => return None,
    };
    let cond_eid = (*cond)?;
    // cond: I < X.length
    let x_name = match ast.get_expr(cond_eid) {
        Expr::BinOp {
            op: BinOp::Lt,
            left,
            right,
        } if matches!(ast.get_expr(*left), Expr::Ident(n) if *n == i_name) => {
            match ast.get_expr(*right) {
                Expr::Member { obj, name } if name == "length" => match ast.get_expr(*obj) {
                    Expr::Ident(n) => n.clone(),
                    _ => return None,
                },
                _ => return None,
            }
        }
        _ => return None,
    };
    let step_eid = (*step)?;
    if !is_i_plus_eq_1(ast, step_eid, &i_name) {
        return None;
    }
    Some((i_name, x_name))
}

pub(super) fn match_split_call_with_lit_sep(ast: &Ast, eid: ExprId) -> Option<(ExprId, ExprId)> {
    if let Expr::Call { callee, args } = ast.get_expr(eid)
        && args.len() == 1
        && let Expr::Member { obj: parent, name } = ast.get_expr(*callee)
        && name == "split"
        && matches!(ast.get_expr(args[0]), Expr::String(_))
    {
        return Some((*parent, args[0]));
    }
    None
}

fn is_zero_lit(ast: &Ast, eid: ExprId) -> bool {
    matches!(ast.get_expr(eid), Expr::Number(n) if *n == 0.0)
}

fn is_i_plus_eq_1(ast: &Ast, eid: ExprId, i_name: &str) -> bool {
    // Either `I = I + 1` (Assign) or `I++` (PostIncr) — accept both.
    if let Expr::Assign { target, value } = ast.get_expr(eid)
        && matches!(ast.get_expr(*target), Expr::Ident(n) if n == i_name)
        && let Expr::BinOp {
            op: BinOp::Add,
            left,
            right,
        } = ast.get_expr(*value)
        && matches!(ast.get_expr(*left), Expr::Ident(n) if n == i_name)
        && matches!(ast.get_expr(*right), Expr::Number(n) if *n == 1.0)
    {
        return true;
    }
    if let Expr::PostIncr { target, .. } = ast.get_expr(eid)
        && matches!(ast.get_expr(*target), Expr::Ident(n) if n == i_name)
    {
        return true;
    }
    false
}
