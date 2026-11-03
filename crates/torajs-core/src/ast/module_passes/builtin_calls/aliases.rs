//! A read of a built-in module's value export, or of its default export
//! when that is the runtime namespace itself (`process`), reads the
//! namespace in place.
//!
//! Such an export is a top-level `const` the module's source binds to
//! the reserved namespace or to one of its members
//! (`export const env = __torajs_process.env`). The namespace and the
//! members the lowering knows by their shape (`process.env.NAME`,
//! `process.stdout.write(s)`) have no value a binding could hold, so
//! each reference resolving to such a binding is rewritten to the
//! namespace path it was bound to, and so is a member read of a
//! namespace object's field over one. An imported name then reads
//! exactly as the global it stands for. A binding nothing reads any
//! more is dropped once the wrapper rewrite is done.
//!
//! A namespace object over such a binding has no value to build: one
//! still read once every member read is rewritten (`typeof ns`,
//! `Object.keys(ns)`, `f(ns)`, a write to one of its fields) rejects
//! the program.

use super::super::super::{Ast, Expr, ExprId, Stmt};
use super::{Shape, drop_stmts, has_direct_eval, in_builtin, top_sites};
use crate::modules::load_builtin::{is_reserved_namespace, namespace_spelling};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// A namespace path: the reserved namespace, and the member of it read.
type Path = (String, Option<String>);

/// What [`inline`] rewrote: the aliases' names, and each namespace
/// object over one with the program spelling of the namespace it reads.
#[derive(Default)]
pub(super) struct Inlined {
    aliases: HashSet<String>,
    objects: HashMap<String, String>,
}

/// Rewrite every read of an alias to the path it was bound to.
pub(super) fn inline(ast: &mut Ast, builtin_exprs: &[Range<usize>]) -> Inlined {
    if builtin_exprs.is_empty() {
        return Inlined::default();
    }
    let aliases = aliases(ast, builtin_exprs);
    if aliases.is_empty() {
        return Inlined::default();
    }
    // a namespace object's static `ns.<export>` read over an alias
    let fields: HashMap<String, HashMap<String, String>> = (ast.namespace_bindings.iter())
        .map(|(ns, exports)| {
            let over: HashMap<String, String> = (exports.iter())
                .filter(|(_, local)| aliases.contains_key(local))
                .cloned()
                .collect();
            (ns.clone(), over)
        })
        .filter(|(_, over)| !over.is_empty())
        .collect();
    let names: HashSet<String> = aliases.keys().chain(fields.keys()).cloned().collect();
    let shape = Shape::of(ast);
    for (site, name) in top_sites(ast, &names) {
        if let Some(path) = aliases.get(&name) {
            // a namespace object's field stays the binding's cell: the
            // object is dropped with it once its reads are rewritten
            if !shape.written(site) && !ast.ns_binding_fields.contains(&site) {
                write_path(ast, site, path);
            }
            continue;
        }
        let Some(&member) = shape.member_of.get(&site) else {
            continue;
        };
        let Expr::Member { name: field, .. } = ast.get_expr(member) else {
            continue;
        };
        let Some(local) = fields.get(&name).and_then(|f| f.get(field)) else {
            continue;
        };
        if !shape.written(member) {
            write_path(ast, member, &aliases[local]);
            ast.tombstone_expr(site);
        }
    }
    let objects = (fields.into_iter())
        .filter_map(|(ns, over)| {
            let local = over.values().next()?;
            Some((ns, namespace_spelling(&aliases[local].0).to_string()))
        })
        .collect();
    Inlined {
        aliases: aliases.into_keys().collect(),
        objects,
    }
}

/// Reject a namespace object over an alias that is still there once the
/// wrapper rewrite dropped every object nothing reads; then drop every
/// alias no reference resolving to the top level reads.
pub(super) fn finish(ast: &mut Ast, inlined: &Inlined) -> Result<(), String> {
    let kept = (ast.stmts.iter()).find_map(|s| match s {
        Stmt::LetDecl { name, .. } => inlined.objects.get_key_value(name),
        _ => None,
    });
    if let Some((ns, module)) = kept {
        return Err(format!(
            "the namespace import `{ns}` of the built-in module `{module}` is used as a value, \
             which is not supported yet; read its members instead (`{ns}.argv`)"
        ));
    }
    let aliases = &inlined.aliases;
    if aliases.is_empty() || has_direct_eval(ast) {
        return Ok(());
    }
    let read: HashSet<String> = top_sites(ast, aliases)
        .into_iter()
        .map(|(_, n)| n)
        .collect();
    let gone: Vec<bool> = (ast.stmts.iter())
        .map(|s| matches!(s, Stmt::LetDecl { name, .. } if aliases.contains(name) && !read.contains(name)))
        .collect();
    if gone.contains(&true) {
        drop_stmts(ast, &gone);
    }
    Ok(())
}

/// Make the expression at `at` read `path`.
fn write_path(ast: &mut Ast, at: ExprId, (ns, member): &Path) {
    let ns = Expr::Ident(ns.clone());
    ast.exprs[at.0 as usize] = match member {
        None => ns,
        Some(name) => Expr::Member {
            obj: ast.add_expr(ns),
            name: name.clone(),
        },
    };
}

/// Every top-level `const`, declared once, that a built-in module's
/// source binds to a namespace path.
fn aliases(ast: &Ast, builtin_exprs: &[Range<usize>]) -> HashMap<String, Path> {
    let mut declared: HashMap<&String, usize> = HashMap::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl { name, .. }
        | Stmt::LetDecl { name, .. }
        | Stmt::ClassDecl { name, .. } = s
        {
            *declared.entry(name).or_default() += 1;
        }
    }
    (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::LetDecl {
                name,
                init,
                mutable: false,
                is_var: false,
                ..
            } if declared.get(name) == Some(&1) && in_builtin(builtin_exprs, *init) => {
                Some((name.clone(), path(ast, *init)?))
            }
            _ => None,
        })
        .collect()
}

/// The namespace path `e` reads, if it reads one.
fn path(ast: &Ast, e: ExprId) -> Option<Path> {
    let reserved = |e: ExprId| match ast.get_expr(e) {
        Expr::Ident(n) if is_reserved_namespace(n) => Some(n.clone()),
        _ => None,
    };
    match ast.get_expr(e) {
        Expr::Member { obj, name } => Some((reserved(*obj)?, Some(name.clone()))),
        _ => Some((reserved(e)?, None)),
    }
}
