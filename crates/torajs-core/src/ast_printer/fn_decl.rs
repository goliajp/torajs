//! The `Stmt::FnDecl` arm of [`super::print_stmt`].

use super::{fmt_params, fmt_type_params, print_stmt};
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Param, Stmt};

/// `Stmt::FnDecl` arm — header line (name + type params + params +
/// return type) then the body stmts one indent deeper.
// mirrors the fields of Stmt::FnDecl
#[allow(clippy::too_many_arguments)]
pub(super) fn print_fn_decl(
    ast: &Ast,
    pad: &str,
    name: &str,
    type_params: &[String],
    params: &[Param],
    return_type: &Option<String>,
    body: &[Stmt],
    indent: usize,
) {
    let ret = return_type.clone().unwrap_or_else(kw::void);
    println!(
        "{pad}FnDecl {name}{}({}): {ret}",
        fmt_type_params(type_params),
        fmt_params(params)
    );
    for s in body {
        print_stmt(ast, s, indent + 1);
    }
}
