//! Which string literals an `import()` call names.

use crate::ast::{Ast, Expr};
use std::collections::HashSet;

use super::DISPATCHER_NAME;

/// The string literals spelled directly as an `import()` specifier.
pub(super) fn import_call_specifiers(ast: &Ast) -> HashSet<&str> {
    let mut out = HashSet::new();
    for e in &ast.exprs {
        let Expr::Call { callee, args } = e else {
            continue;
        };
        if !matches!(&ast.exprs[callee.0 as usize], Expr::Ident(n) if n == DISPATCHER_NAME) {
            continue;
        }
        if let Some(Expr::String(lit)) = args.first().map(|a| &ast.exprs[a.0 as usize])
            && let Some(lit) = lit.as_str()
        {
            out.insert(lit);
        }
    }
    out
}
