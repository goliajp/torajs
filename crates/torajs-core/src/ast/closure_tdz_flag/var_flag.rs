//! A typed `var` something reaches before its declaration has run.
//! §10.2.11 step 27 / §16.1.7 step 16 bind the name to undefined when
//! the scope is entered, and the hoist keeps such a `var` in a typed
//! slot — a `let` of its list by then, with a width that may have no
//! bit pattern for undefined. The declarations it keeps are named by
//! the hoist's own rule (`var_hoist::kept_inits`).
//!
//! What reaches the binding early is settled per declaration
//! (`early`): the list's statements ahead of it, and the closures,
//! class bodies and named functions those can call into. A read there
//! the list itself makes is settled at compile time later
//! (`tdz_reads::var_early`); the rest depends on whether anything
//! writes the binding early as well.
//!
//! Nothing writes it early: a function, closure or class body that
//! reads a `string` or pointer-shaped one reads undefined until the
//! declaration runs. Each such read
//! becomes `flag ? x : u`, off a flag set right after the declaration,
//! `u` the width's undefined: `__undef_slot__number` /
//! `__undef_slot__string`, which keep the read typed, or `undefined`
//! (a pointer-shaped read stays typed as its nullable form). Every
//! other read keeps the plain slot.
//!
//! Something writes it early: the declaration is left to the dead-zone
//! path of the `let` it becomes (`tdz_reads::var_early`).

mod early;

use super::super::source_dunder_idents::is_program_binding;
use super::super::var_hoist::kept_inits;
use super::super::{Ast, Expr, ExprId, Stmt, UNDEF_SLOT_MARKER, keeps_type_early};
use super::reach::first_runnable;
use super::{at, flat_paths};
use early::early_sites;

#[derive(Clone, Copy, PartialEq)]
enum Width {
    Num,
    Bool,
    Str,
    Ptr,
}

impl Width {
    fn of(ann: Option<&str>) -> Width {
        match ann {
            Some("number") => Width::Num,
            Some("boolean") => Width::Bool,
            Some("string") => Width::Str,
            _ => Width::Ptr,
        }
    }

    /// How a read of this width spells undefined.
    fn undefined(self) -> String {
        match self {
            Width::Num => format!("{UNDEF_SLOT_MARKER}number"),
            Width::Str => format!("{UNDEF_SLOT_MARKER}string"),
            Width::Bool | Width::Ptr => "undefined".to_string(),
        }
    }
}

/// `bound` — the names the scope binds before its `var`s.
pub(super) fn flag_vars(
    ast: &mut Ast,
    stmts: &mut Vec<Stmt>,
    bound: &[String],
    counter: &mut usize,
) {
    let mut paths: Vec<Vec<usize>> = Vec::new();
    flat_paths(stmts, &mut Vec::new(), &mut paths);
    let kept = kept_inits(stmts, bound, |ann, init| keeps_type_early(ast, ann, init));
    let mut inserts: Vec<(usize, Stmt)> = Vec::new();
    for j in 0..paths.len() {
        let (name, ann, init) = match at(stmts, &paths[j]) {
            Stmt::LetDecl {
                name,
                type_ann,
                init,
                is_var: true,
                ..
            } if paths[j].len() == 1 && kept.contains(init) && is_program_binding(ast, name) => {
                (name.clone(), type_ann.clone(), *init)
            }
            _ => continue,
        };
        let width = Width::of(ann.as_deref());
        if matches!(width, Width::Num | Width::Bool) {
            continue;
        }
        let early = early_sites(ast, stmts, &paths, j, &name, init);
        if early.written() {
            continue;
        }
        let reads = early.deferred_reads();
        if reads.is_empty() {
            continue;
        }
        *counter += 1;
        let flag = format!("__tdzv{}_{name}", *counter);
        let undefined = width.undefined();
        for eid in reads {
            read_through(ast, eid, &flag, &name, &undefined);
        }
        let set = set_flag(ast, &flag);
        inserts.push((paths[j][0] + 1, Stmt::Expr(set)));
        let init = ast.add_expr(Expr::Bool(false));
        let decl = Stmt::LetDecl {
            mutable: true,
            name: flag,
            type_ann: Some("boolean".into()),
            init,
            is_var: false,
        };
        inserts.push((paths[first_runnable(stmts, &paths)][0], decl));
    }
    // back to front, so each position still names the statement it did
    inserts.sort_by_key(|(i, _)| std::cmp::Reverse(*i));
    for (i, s) in inserts {
        stmts.insert(i, s);
    }
}

/// `flag = true`
fn set_flag(ast: &mut Ast, flag: &str) -> ExprId {
    let target = ast.add_expr(Expr::Ident(flag.to_string()));
    let value = ast.add_expr(Expr::Bool(true));
    ast.add_expr(Expr::Assign { target, value })
}

/// The read becomes `flag ? x : <undefined>`.
fn read_through(ast: &mut Ast, eid: ExprId, flag: &str, name: &str, undefined: &str) {
    let cond = ast.add_expr(Expr::Ident(flag.to_string()));
    let then_branch = ast.add_expr(Expr::Ident(name.to_string()));
    let else_branch = ast.add_expr(Expr::Ident(undefined.to_string()));
    ast.exprs[eid.0 as usize] = Expr::Ternary {
        cond,
        then_branch,
        else_branch,
    };
}
