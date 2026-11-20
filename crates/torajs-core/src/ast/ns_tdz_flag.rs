//! §10.4.6.8 → §9.1.1.1.6 — a module namespace field over a `let` /
//! `const` the entry declares AFTER the namespace object exists
//! (`import * as ns from "./self"` at the top, `export let x` further
//! down) reads the binding through the object before its declaration
//! has run: a ReferenceError, the binding's temporal dead zone. The
//! object's field is a cell over the binding's slot
//! (`try_emit_ns_binding_field`), and a slot cannot tell that dead
//! zone from a binding initialized to `undefined` or `0`, so each such
//! binding gets a runtime initialization flag: `let __nsinit_<x>:
//! boolean = false` declared in front of the first namespace literal
//! naming it, `__nsinit_<x> = true` set right after the declaration
//! (both inside a transparent `Multi`, so no index of the list moves),
//! and the flag's slot handed to the cell when the field is defined.
//! The static `ns.x` read is already the binding's own read
//! (`read_through_namespace`) and takes the closure dead-zone flag;
//! this flag serves the reflective faces — a dynamic `ns[k]`, `Object.
//! keys`, a descriptor, for-in — which reach the binding only through
//! the cell.
//!
//! Runs after `flag_closure_tdz`, over the same flat view of the
//! top-level list (`Multi` is transparent). A binding of a module only
//! an import() reaches, initialized at that import, has a flag of its
//! own (`dyn_init`) for its other references; a namespace literal over
//! it — the module's own `__dyn_ns_c<k>`, or an `import defer`
//! namespace's ordinary object, both built at program start — gets
//! this flag over it, set right after the initializing write
//! ([`deferred_cell_fields`]).

use std::collections::{HashMap, HashSet};

mod dyn_init;
pub(crate) use dyn_init::set_after;
pub use dyn_init::{flag_dyn_init_tdz, is_dyn_init_raise_fn};

use super::closure_tdz_flag::{at, at_mut, flat_paths, wrap};
use super::{Ast, Expr, ExprId, Stmt};
use crate::ast::type_ann::kw;

/// The flag's spelling: this prefix plus the binding's own name. The
/// lowering finds a field's flag by this spelling among the promoted
/// globals, so no table has to carry the pairing.
pub const NS_INIT_FLAG_PREFIX: &str = "__nsinit_";

/// The spelling of a `var`'s flag a namespace field's cell reads
/// undefined off until it is set (§16.2.1.6.4 binds the `var` to
/// undefined, so it has no dead zone): this prefix plus the binding's
/// own name, found the same way ([`ns_var_flag`]).
pub const NS_VAR_FLAG_PREFIX: &str = "__nsvar_";
/// The prefix of a `var`'s flag whose plain spelling the program uses.
const NS_VAR_FLAG_ALT_PREFIX: &str = "__nsvar$";

/// The flag of the `var` `name`: [`NS_VAR_FLAG_PREFIX`] plus the name,
/// or, where the program itself spells that, the first
/// `__nsvar$<k>_<name>` it does not spell. Both the pass minting the
/// flag and the lowering finding it ask here.
pub(crate) fn ns_var_flag(ast: &Ast, name: &str) -> String {
    let mut flag = format!("{NS_VAR_FLAG_PREFIX}{name}");
    let mut k = 0usize;
    while ast.source_dunder_idents.contains(&flag) {
        k += 1;
        flag = format!("{NS_VAR_FLAG_ALT_PREFIX}{k}_{name}");
    }
    flag
}

/// Whether `name` is spelled the way [`ns_var_flag`] spells a flag.
pub(crate) fn is_ns_var_flag_spelling(name: &str) -> bool {
    name.starts_with(NS_VAR_FLAG_PREFIX)
        || name
            .strip_prefix(NS_VAR_FLAG_ALT_PREFIX)
            .is_some_and(|rest| {
                let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                digits > 0 && rest[digits..].starts_with('_')
            })
}

pub fn flag_ns_tdz(ast: &mut Ast) {
    if ast.namespace_bindings.is_empty() && ast.deferred_inits.is_empty() {
        return;
    }
    let mut paths: Vec<Vec<usize>> = Vec::new();
    flat_paths(&ast.stmts, &mut Vec::new(), &mut paths);
    // `let` / `const` only: a `var` is initialized when its scope is
    // entered and has no dead zone
    let mut decls: HashMap<String, usize> = HashMap::new();
    for (j, p) in paths.iter().enumerate() {
        if let Stmt::LetDecl {
            name,
            is_var: false,
            ..
        } = at(&ast.stmts, p)
        {
            decls.insert(name.clone(), j);
        }
    }
    // (literal index, binding) for every field a namespace literal
    // names ahead of the binding's declaration
    let mut wanted: Vec<(usize, String)> = Vec::new();
    for (i, p) in paths.iter().enumerate() {
        let Stmt::LetDecl { name, init, .. } = at(&ast.stmts, p) else {
            continue;
        };
        if !ast.namespace_bindings.contains_key(name) {
            continue;
        }
        let Expr::ObjectLit { fields } = ast.get_expr(*init) else {
            continue;
        };
        for (_, v) in fields {
            if let Expr::Ident(n) = ast.get_expr(*v)
                && ast.ns_binding_fields.contains(v)
                && (decls.get(n).is_some_and(|&j| j > i) || ast.deferred_inits.contains_key(n))
                && !ast.deferred_var(n)
                && !wanted.iter().any(|(_, w)| w == n)
            {
                wanted.push((i, n.clone()));
            }
        }
    }
    // a binding initialized at its import is set where its write runs
    let mut at_write: HashMap<ExprId, Stmt> = HashMap::new();
    for local in wanted.iter().map(|(_, l)| l) {
        let flag = format!("{NS_INIT_FLAG_PREFIX}{local}");
        let target = ast.add_expr(Expr::Ident(flag));
        let value = ast.add_expr(Expr::Bool(true));
        let set = Stmt::Expr(ast.add_expr(Expr::Assign { target, value }));
        match init_write(ast, local) {
            Some(w) => drop(at_write.insert(w, set)),
            // its write never runs: the field stays in its dead zone
            None if ast.unrun_inits.contains(local) => {}
            None => wrap(at_mut(&mut ast.stmts, &paths[decls[local]]), |s| {
                vec![s, set]
            }),
        }
    }
    for s in ast.stmts.iter_mut() {
        if at_write.is_empty() {
            break;
        }
        set_after(s, &mut at_write);
    }
    assert!(
        at_write.is_empty(),
        "flag_ns_tdz: an initializing write has no place"
    );
    for (i, local) in wanted {
        let decl = flag_decl(ast, &local);
        wrap(at_mut(&mut ast.stmts, &paths[i]), |s| vec![decl, s]);
    }
}

/// `let __nsinit_<local>: boolean = false`
fn flag_decl(ast: &mut Ast, local: &str) -> Stmt {
    Stmt::LetDecl {
        mutable: true,
        name: format!("{NS_INIT_FLAG_PREFIX}{local}"),
        type_ann: Some(kw::boolean()),
        init: ast.add_expr(Expr::Bool(false)),
        is_var: false,
    }
}

/// The initializing write of a binding whose initialization waits for
/// its import (`Ast::init_writes`).
pub(crate) fn init_write(ast: &Ast, name: &str) -> Option<ExprId> {
    if !ast.deferred_inits.contains_key(name) {
        return None;
    }
    ast.init_writes.iter().copied().find(|w| {
        matches!(ast.get_expr(*w), Expr::Assign { target, .. }
            if matches!(ast.get_expr(*target), Expr::Ident(n) if n == name))
    })
}

/// The fields of a namespace literal over a binding whose
/// initialization waits for its import. The literal is built at
/// program start, before that import, and may be read while the
/// binding's own evaluation is still running (an import cycle), so the
/// field is a cell over the binding
/// (`ns_live_exports`) that answers its dead zone off this pass's flag
/// (§10.4.6.8 → §9.1.1.1.6), not a read of the binding where the
/// literal is built: `dyn_init` leaves these reads unguarded, and the
/// lowering must not fall back to a copy for one
/// (`try_emit_ns_binding_field`).
pub(crate) fn deferred_cell_fields(ast: &Ast) -> HashSet<ExprId> {
    if ast.deferred_inits.is_empty() {
        return HashSet::new();
    }
    (ast.ns_binding_fields.iter().copied())
        .filter(|v| {
            matches!(ast.get_expr(*v), Expr::Ident(n)
                if ast.deferred_inits.contains_key(n) && !ast.deferred_var(n))
        })
        .collect()
}
