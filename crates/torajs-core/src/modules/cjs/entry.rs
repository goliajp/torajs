//! What the entry's own code asks of CommonJS: its `require` calls,
//! read before the walk splices any module in, and its `__filename` and
//! `__dirname`.
//!
//! Node runs a CommonJS entry in the same wrapper as any module, so the
//! entry sees its own file's absolute path and directory; Bun gives an
//! entry of either kind both. The free references are renamed to
//! `__cjs_filename` / `__cjs_dirname`, declared at the front of the
//! program with the values they had at build time (a module the walk
//! splices in may declare a `__filename` of its own); each a `const` of
//! type `string`, or a `let` of type `any` when the entry assigns it.

use crate::ast::{Ast, Expr, ExprId};
use std::collections::HashSet;
use std::path::Path;

use super::missing::js_string;
use super::{Sites, free_sites, imports, require_call, sites_of};

/// Which of its own `__filename` and `__dirname` the entry names: for
/// each, none when it does not, else whether it assigns it.
pub(in crate::modules) struct Names {
    file: Option<bool>,
    dir: Option<bool>,
}

/// The entry's `require` calls and the names it uses: one pass over
/// its expressions for both, then the scope walk for whichever it met.
/// The free references to the names are renamed here.
pub(in crate::modules) fn scan(ast: &mut Ast) -> (Sites, Option<Names>) {
    let mut found = Vec::new();
    let mut named = false;
    for (i, e) in ast.exprs.iter().enumerate() {
        if let Some((callee, spec)) = require_call(ast, e) {
            found.push((i, callee, spec));
        } else if let Expr::Ident(n) = e
            && (n == "__filename" || n == "__dirname")
        {
            named = true;
        }
    }
    let sites = sites_of(ast, 0..ast.exprs.len(), &ast.stmts, found);
    let names = if named { rename(ast) } else { None };
    (sites, names)
}

/// Rename the free `__filename` / `__dirname` references of the entry.
fn rename(ast: &mut Ast) -> Option<Names> {
    let free = |ast: &Ast, name: &str| -> HashSet<ExprId> {
        if imports(&ast.stmts, name) {
            HashSet::new()
        } else {
            free_sites(ast, &ast.stmts, name)
        }
    };
    let file = free(ast, "__filename");
    let dir = free(ast, "__dirname");
    if file.is_empty() && dir.is_empty() {
        return None;
    }
    let written = |set: &HashSet<ExprId>| {
        (!set.is_empty()).then(|| {
            ast.exprs.iter().any(|e| match e {
                Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => set.contains(target),
                _ => false,
            })
        })
    };
    let names = Names {
        file: written(&file),
        dir: written(&dir),
    };
    for (set, to) in [(&file, "__cjs_filename"), (&dir, "__cjs_dirname")] {
        for id in set {
            ast.exprs[id.0 as usize] = Expr::Ident(to.to_string());
        }
    }
    Some(names)
}

/// Declare the `names` [`scan`] found at the front of the program: the
/// entry file's absolute path `entry` and its directory (Node's
/// `[stdin]` and `.` for standard input).
pub(in crate::modules) fn declare(
    ast: &mut Ast,
    names: Option<Names>,
    entry: Option<&Path>,
) -> Result<(), String> {
    let Some(n) = names else {
        return Ok(());
    };
    let (file, dir) = match entry {
        Some(p) => {
            let p = (p.canonicalize()).map_err(|e| format!("canonicalize {}: {e}", p.display()))?;
            let d = p.parent().unwrap_or(&p).to_string_lossy().into_owned();
            (p.to_string_lossy().into_owned(), d)
        }
        None => ("[stdin]".to_string(), ".".to_string()),
    };
    let mut src = String::new();
    for (named, name, value) in [
        (n.file, "__cjs_filename", file),
        (n.dir, "__cjs_dirname", dir),
    ] {
        let Some(written) = named else { continue };
        let (decl, ty) = if written {
            ("let", "any")
        } else {
            ("const", "string")
        };
        src.push_str(&format!("{decl} {name}: {ty} = {};\n", js_string(&value)));
    }
    let stmts = crate::parser::entry::synth::parse_synth_source(ast, &src)
        .map_err(|e| format!("entry __filename scaffold parse: {e}"))?;
    ast.stmts.splice(0..0, stmts);
    Ok(())
}
