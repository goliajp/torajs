//! A `var` the hoist kept in a typed slot is a `let` by now, but it has
//! no dead zone: §10.2.11 step 27 / §16.1.7 step 16 bind it to undefined
//! when the scope is entered, so a read written earlier in the same list
//! than its declaration reads undefined (§14.3.2), whenever it happens.
//!
//! The declaration is the list's own (the escape hatch keeps only a
//! function body's or the script's own declarators), so the read is
//! settled at compile time: it becomes the width's undefined spelling.
//! A `number` reads the F64 sentinel (`__undef_slot__number`) and a
//! `string` the string one, which keep the read's static type; every
//! other width reads plain `undefined`.
//!
//! A declaration something writes before it runs is not settled here:
//! `closure_tdz_flag::var_flag` moved it to the head of its list. A list
//! that pass does not scan and that writes a declaration ahead of itself
//! keeps it out of [`Ast::var_typed_inits`], read as the `let` it was
//! made into.

use std::collections::HashSet;

use super::super::desugar_with::walk::{expr_children, stmt_children_ref, stmt_exprs};
use super::super::{Ast, Expr, ExprId, Stmt, UNDEF_SLOT_MARKER};
use super::{collect_bound_names, flatten};

impl Ast {
    /// Whether the declaration of `name` initialized by `init` is a `var`
    /// made into a `let`: one the hoist kept in a typed slot
    /// ([`Ast::var_typed_inits`]) or a typed one of a module only an
    /// import() reaches ([`Ast::deferred_vars`]). A `var` is bound to
    /// undefined when its scope is entered (§10.2.11 step 27, §16.1.7
    /// step 16, §16.2.1.6.4), so it has no dead zone, not even in its
    /// own initializer.
    pub(crate) fn var_without_dead_zone(&self, name: &str, init: ExprId) -> bool {
        self.var_typed_inits.contains(&init)
            || (self.deferred_vars.contains(name) && self.deferred_inits.get(name) == Some(&init))
    }

    /// [`Ast::var_without_dead_zone`] for a binding initialized at its
    /// import, named alone.
    pub(crate) fn deferred_var(&self, name: &str) -> bool {
        (self.deferred_inits.get(name)).is_some_and(|&init| self.var_without_dead_zone(name, init))
    }
}

/// Rewrite every early read of a typed `var` in the script's list and in
/// each top-level function body (every nested function is top-level by
/// now, and no other list holds a kept declaration). Runs before the
/// dead-zone marks, which skip what stays in [`Ast::var_typed_inits`].
pub(super) fn read_undefined(ast: &mut Ast) {
    if ast.var_typed_inits.is_empty() {
        return;
    }
    let mut reads: Vec<(ExprId, String)> = Vec::new();
    let mut written: Vec<ExprId> = Vec::new();
    let top = super::super::toplevel_stmts_flat(ast);
    early_reads(ast, &top, &mut reads, &mut written);
    for s in &top {
        if let Stmt::FnDecl { body, .. } = s {
            let mut flat: Vec<&Stmt> = Vec::new();
            flatten(body, &mut flat);
            early_reads(ast, &flat, &mut reads, &mut written);
        }
    }
    for init in written {
        ast.var_typed_inits.remove(&init);
    }
    reads.retain(|(e, _)| !ast.module_foreign_reads.contains(e));
    for (eid, spelling) in reads {
        ast.exprs[eid.0 as usize] = Expr::Ident(spelling);
    }
}

fn early_reads(
    ast: &Ast,
    flat: &[&Stmt],
    out: &mut Vec<(ExprId, String)>,
    written: &mut Vec<ExprId>,
) {
    for (j, s) in flat.iter().enumerate() {
        let Stmt::LetDecl {
            name,
            init,
            type_ann,
            is_var: false,
            ..
        } = s
        else {
            continue;
        };
        if !ast.var_typed_inits.contains(init)
            || !super::super::source_dunder_idents::is_program_binding(ast, name)
        {
            continue;
        }
        let mut found = Reads::default();
        for earlier in &flat[..j] {
            let mut bound: HashSet<&str> = HashSet::new();
            collect_bound_names(earlier, &mut bound);
            if !bound.contains(name.as_str()) {
                walk_stmts(ast, earlier, name, &mut found);
            }
        }
        // the declaration's own initializer runs before its store
        if !ast.type_only_inits.contains(init) {
            walk_expr(ast, *init, name, &mut found);
        }
        if found.written {
            written.push(*init);
            continue;
        }
        let spelling = match type_ann.as_deref() {
            Some(t @ ("number" | "string")) => format!("{UNDEF_SLOT_MARKER}{t}"),
            _ => "undefined".to_string(),
        };
        out.extend(found.reads.into_iter().map(|e| (e, spelling.clone())));
    }
}

/// The reads of one name, and whether anything writes it.
#[derive(Default)]
struct Reads {
    reads: Vec<ExprId>,
    written: bool,
}

fn walk_stmts(ast: &Ast, s: &Stmt, name: &str, found: &mut Reads) {
    // a hoisted declaration holding its initializer only for the type:
    // the initializer runs where the declaration stood
    if let Stmt::LetDecl { init, .. } = s
        && ast.type_only_inits.contains(init)
        && ast.var_typed_inits.contains(init)
    {
        return;
    }
    for root in stmt_exprs(s) {
        walk_expr(ast, root, name, found);
    }
    for c in stmt_children_ref(s) {
        walk_stmts(ast, c, name, found);
    }
}

fn walk_expr(ast: &Ast, eid: ExprId, name: &str, found: &mut Reads) {
    match ast.get_expr(eid) {
        Expr::Ident(n) if n == name => found.reads.push(eid),
        Expr::Assign { target, value } => {
            match ast.get_expr(*target) {
                Expr::Ident(n) if n == name => found.written = true,
                _ => walk_expr(ast, *target, name, found),
            }
            walk_expr(ast, *value, name, found);
        }
        Expr::PostIncr { target, .. } if matches!(ast.get_expr(*target), Expr::Ident(n) if n == name) =>
        {
            found.written = true;
        }
        _ => {
            for c in expr_children(ast, eid) {
                walk_expr(ast, c, name, found);
            }
        }
    }
}
