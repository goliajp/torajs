//! Which string literals an `import()` call names.

use crate::ast::{Ast, Expr, ExprId};
use std::collections::HashSet;
use torajs_resolve::Specifier;

use super::DISPATCHER_NAME;
use crate::modules::load_text::Synthetic;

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

/// The `import()` calls whose specifier is a literal and whose options
/// are a literal `{ with: { type: "text" } }` (or `"bytes"`): each
/// names a text or bytes module the build can read ahead, in source
/// order, once per pair.
pub(super) fn import_call_synthetic_requests(ast: &Ast) -> Vec<(&str, Synthetic)> {
    let mut out: Vec<(&str, Synthetic)> = Vec::new();
    for e in &ast.exprs {
        let Expr::Call { callee, args } = e else {
            continue;
        };
        if !matches!(&ast.exprs[callee.0 as usize], Expr::Ident(n) if n == DISPATCHER_NAME) {
            continue;
        }
        let (Some(Expr::String(lit)), Some(opts)) =
            (args.first().map(|a| &ast.exprs[a.0 as usize]), args.get(1))
        else {
            continue;
        };
        let (Some(lit), Some(kind)) = (lit.as_str(), literal_type(ast, *opts)) else {
            continue;
        };
        if !out.contains(&(lit, kind)) {
            out.push((lit, kind));
        }
    }
    out
}

/// The module type a literal `{ with: { type: "<t>" } }` asks for,
/// when it is a text or bytes module.
fn literal_type(ast: &Ast, opts: ExprId) -> Option<Synthetic> {
    let field = |obj: ExprId, key: &str| match &ast.exprs[obj.0 as usize] {
        Expr::ObjectLit { fields } => fields.iter().find(|(k, _)| *k == key).map(|(_, v)| *v),
        _ => None,
    };
    let ty = field(field(opts, "with")?, "type")?;
    match &ast.exprs[ty.0 as usize] {
        Expr::String(t) => Synthetic::of_type(t.as_str()?),
        _ => None,
    }
}

/// The built-in modules an `import()` call resolves to: each one's body
/// waits for its import with the rest of a program's import-time bodies
/// (`dyn_body`), alone or beside the others. As a candidate, any other,
/// alone or beside one of these, would have the program's modules only
/// an `import()` reaches initialize at program start, fail the build, or
/// read a namespace before it is initialized, so an `import()` of it
/// stays a miss and rejects.
const READY: [&str; 8] = [
    "events",
    "fs",
    "os",
    "path",
    "path/posix",
    "process",
    "test",
    "util/types",
];

/// Whether `lit` names a built-in module in [`READY`] and is spelled as
/// some `import()` call's specifier: it resolves as a static import of
/// it does. A string naming one anywhere else is no request for it.
pub(super) fn names_builtin(lit: &str, specifiers: &HashSet<&str>) -> bool {
    specifiers.contains(lit)
        && matches!(Specifier::parse(lit), Ok(Specifier::Builtin(name)) if READY.contains(&name))
}
