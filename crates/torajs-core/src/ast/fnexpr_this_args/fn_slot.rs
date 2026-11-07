//! The by-name FnDecl param table the call-argument censuses read.

use super::super::Stmt;

/// FnDecl type-params + params by name over the whole program (fn
/// bodies and blocks recurse). A second decl of the same name
/// poisons the entry to `None` — a by-name call cannot tell which
/// one runs.
pub(super) type FnSig<'a> = (&'a [String], &'a [super::super::Param]);

pub(super) fn collect_fn_decl_params<'a>(
    stmts: &'a [Stmt],
    out: &mut std::collections::HashMap<&'a str, Option<FnSig<'a>>>,
) {
    for s in stmts {
        match s {
            Stmt::FnDecl {
                name,
                type_params,
                params,
                body,
                ..
            } => {
                out.entry(name.as_str())
                    .and_modify(|e| *e = None)
                    .or_insert(Some((type_params.as_slice(), params.as_slice())));
                collect_fn_decl_params(body, out);
            }
            Stmt::Block(inner) | Stmt::Multi(inner) => collect_fn_decl_params(inner, out),
            _ => {}
        }
    }
}
