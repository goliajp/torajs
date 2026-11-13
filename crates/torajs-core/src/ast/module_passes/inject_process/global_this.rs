//! `globalThis.process` read: the global object's `process`, the
//! global one whatever binds the name where it is read. The pass that
//! rewrites `globalThis.<builtin>` reads to the bare name runs after
//! this one, so a read through it would reach none of the members this
//! pass gives the object (`versions`, `pid`, the object itself as a
//! value). It reads the reserved spelling of the namespace instead,
//! which no program binds; a write or `delete` through `globalThis`
//! keeps its member shape, as that pass keeps it.

use super::super::super::globalthis_member::binds_anywhere;
use super::super::super::{Ast, Expr, ExprId};
use crate::check_type_of_ident::host_names;
use crate::modules::load_builtin::RESERVED_PROCESS;

/// Rewrite every `globalThis.process` read to the reserved spelling,
/// unless the program binds `globalThis` itself.
pub(super) fn to_reserved(ast: &mut Ast) {
    let is_global = |e: ExprId| matches!(ast.get_expr(e), Expr::Ident(n) if n == "globalThis");
    let sites: Vec<usize> = (ast.exprs.iter().enumerate())
        .filter(|(_, e)| matches!(e, Expr::Member { obj, name } if name == "process" && is_global(*obj)))
        .map(|(i, _)| i)
        .collect();
    if sites.is_empty()
        || binds_anywhere(ast, "globalThis")
        || !host_names::available("process", host_names::profile(ast))
    {
        return;
    }
    let written = |i: usize| {
        let id = ExprId(i as u32);
        (ast.exprs.iter()).any(|e| match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => *target == id,
            Expr::Delete { expr } => *expr == id,
            _ => false,
        })
    };
    let reads: Vec<usize> = sites.into_iter().filter(|i| !written(*i)).collect();
    for i in reads {
        let Expr::Member { obj, .. } = ast.exprs[i] else {
            continue;
        };
        ast.exprs[i] = Expr::Ident(RESERVED_PROCESS.to_string());
        ast.tombstone_expr(obj);
    }
}
