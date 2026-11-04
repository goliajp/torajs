//! A call of a method unrelated classes share that leaves an argument
//! to the body it reaches.
//!
//! The call site cannot be padded by name when the owners' defaults
//! disagree, but a receiver of a class type reaches only bodies the
//! lowering tells apart, and each is handed its own default there
//! (`Ast::contested_defaults`). The call may therefore omit, or write
//! `undefined` for, a position every owner binds itself. A written
//! argument is still checked against its parameter.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use crate::check_type_of_member_accessor::class_name_of;

/// The declaration `callee` reads, when it is a method read off a
/// class-typed receiver and some unrelated class shares its name.
fn decl(checker: &Checker, ast: &Ast, callee: ExprId) -> Option<String> {
    if ast.contested_defaults.is_empty() {
        return None;
    }
    let Expr::Member { obj, name } = ast.get_expr(callee) else {
        return None;
    };
    let cname = class_name_of(checker.expr_types.get(obj)?, ast)?;
    Some(format!("__cm_{cname}__{name}"))
}

/// How many trailing parameters the call leaves to the T-28 undefined
/// pad, or, for a method of a shared name, to each body it may reach
/// when every one of them binds each of those itself.
///
/// An argument written as `undefined` at a position every body binds is
/// typed as the `undefined` it is, so it is not checked against the
/// parameter: the lowering hands the body its default there, at the
/// positions this records (`Checker::own_default_undefined`).
pub(super) fn missing(
    checker: &mut Checker,
    ast: &Ast,
    callee: ExprId,
    args: &[ExprId],
    params: &mut [Type],
) -> Option<usize> {
    let table = &ast.contested_defaults;
    // the row checks against the signature the call does
    let row = (decl(checker, ast, callee).and_then(|d| table.row(&d)))
        .filter(|r| r.arity() == params.len());
    // a binding of that name, local or module-scope, shadows the
    // global, and so does one the read comes ahead of
    let undef = |a: &ExprId| {
        matches!(ast.get_expr(*a), Expr::Ident(n) if n == "undefined")
            && checker.lookup("undefined").is_none()
            && !checker.globals.contains_key("undefined")
            && !checker.tdz_reads.contains(a)
    };
    let written: Vec<usize> = row.map_or(Vec::new(), |row| {
        let at = args.iter().enumerate().take(params.len());
        at.filter(|(i, a)| row.binds(*i) && undef(a))
            .map(|(i, _)| i)
            .collect()
    });
    for &i in &written {
        params[i] = Type::Undefined;
    }
    // a walk under another scope (a speculative pre-pass) is redone
    // by the statement itself, whose reading is the one that stands
    if written.is_empty() {
        checker.own_default_undefined.remove(&callee);
    } else {
        checker.own_default_undefined.insert(callee, written);
    }
    let (n, len) = (args.len(), params.len());
    crate::check_type_of_call_t28_pad::missing(params, n).or_else(|| {
        let row = row?;
        (n < len && (n..len).all(|i| row.binds(i))).then(|| len - n)
    })
}
