//! `Function(...)` whose arguments are not all compile-time constants
//! (§20.2.1.1). The parent assembles the source at compile time only
//! when every argument is a constant; any other argument list is known
//! only at run time, so the call goes to the Function constructor
//! itself, read as a value and called through the `any` lane: its cell
//! runs CreateDynamicFunction's ToString steps and then
//! HostEnsureCanCompileStrings (torajs-anyvalue `dynamic_code`). The
//! `new Function(...)` form already reaches the same cell through its
//! constructor path.

use super::super::super::{Ast, Expr, ExprId};
use super::function_ctor_args;
use crate::ast::type_ann::kw;

/// Point every call `Function(<args>)` the constant assembly left in
/// place, because some argument is not a compile-time constant, at
/// `(Function as any)`. Run only where `Function` is the global
/// binding.
pub(super) fn route_runtime_calls(ast: &mut Ast) {
    for i in 0..ast.exprs.len() {
        let Expr::Call { callee, args } = &ast.exprs[i] else {
            continue;
        };
        let is_ctor = matches!(&ast.exprs[callee.0 as usize], Expr::Ident(n) if n == "Function");
        if !is_ctor || args.is_empty() || function_ctor_args(ExprId(i as u32), ast).is_some() {
            continue;
        }
        let args = args.clone();
        let value = ast.add_expr(Expr::Ident("Function".to_string()));
        let callee = ast.add_expr(Expr::As {
            expr: value,
            ty_ann: kw::any(),
        });
        ast.exprs[i] = Expr::Call { callee, args };
    }
}
