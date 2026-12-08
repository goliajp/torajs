//! The function declarations a boxed-entry call of another face may
//! reach as a bare code address.
//!
//! `let g = ap; g(1, (x) => x + 1)` hands a function argument of
//! another face to `g` (`check_type_of_call::fn_face::unseen_callee`),
//! and the call rides the boxed entry of the fn object the pointer `g`
//! holds stands for. A declaration only read through bare-pointer
//! slots has no such object, so each declaration that is read as a
//! value and fits a recorded face gets its relay shell here, minted the
//! way an escaped callback's is (`named_cb`), and a shell already
//! declared with no construction site gets one. The shell is loose, so
//! the run that follows gives it the twin pair whose adapter hands a
//! fn-typed slot's argument to the all-`any` twin.
//!
//! A declaration read as a value anywhere its function object may be
//! called other than through its typed face (`decl_reads`) gets its
//! shell the same way. That covers one handed by name to a `.then` /
//! `.catch` over a `Promise<any>` (`FaceSlots::then_bare`): the reaction
//! finds the shell's adapter by the declaration's address and hands a
//! value its parameter lane cannot hold to the twin.

use std::collections::HashSet;

use super::named_cb::{declared, mint_shell, wrappable};
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::{Checker, Type};

/// Mint the shell of every declaration a recorded face may hold, and of
/// every declaration whose function object may be called other than
/// through its typed face.
pub(super) fn mint_shells(c: &mut Checker, ast: &mut Ast) {
    // the shared reads borrow the program, so they end before it grows
    let (mut names, loose) = {
        let mut value_reads = ValueReads::default();
        let names = face_names(c, ast, &mut value_reads);
        let loose = super::decl_reads::loose_decls(c, ast, &mut value_reads);
        (names, loose)
    };
    // the reaction table finds the twin of each `then_bare` handler by
    // its declaration's address, so each one must be loose
    debug_assert!(
        (c.face_slots.then_bare.values()).all(|f| loose.contains(f)),
        "a then_bare handler is not loose"
    );
    for f in loose {
        if !names.contains(&f) {
            names.push(f);
        }
    }
    for name in names {
        if !wrappable(c, ast, &name) {
            continue;
        }
        let held = (crate::ast::shell_names(&name).into_iter()).find(|s| declared(ast, s));
        let shell = held.clone().unwrap_or_else(|| format!("__forward_{name}"));
        // a shell the desugar minted for a value it later read as a bare
        // pointer (`function mk(): Op { return ap }`) keeps no site, and
        // without one it takes no twin
        if held.is_some() && super::construction_site(ast, &shell).is_some() {
            continue;
        }
        // the shell's construction site: no statement reads it, the
        // value is the one the pointer finds by its address
        let site = ast.add_expr(Expr::Closure {
            fn_name: shell.clone(),
            captures: Vec::new(),
        });
        let checked = match held {
            Some(_) => check_at(c, ast, &shell, site),
            None => mint_shell(c, ast, &shell, &name, site),
        };
        if !checked {
            ast.exprs[site.0 as usize] = Expr::Number(0.0);
        }
    }
}

/// The identifiers the program reads other than as a callee, gathered
/// on first use.
#[derive(Default)]
pub(super) struct ValueReads<'a> {
    names: Option<HashSet<&'a str>>,
}

impl<'a> ValueReads<'a> {
    pub(super) fn names(&mut self, ast: &'a Ast) -> &HashSet<&'a str> {
        self.names.get_or_insert_with(|| {
            let callees: HashSet<ExprId> = (ast.exprs.iter())
                .filter_map(|e| match e {
                    Expr::Call { callee, .. } => Some(*callee),
                    _ => None,
                })
                .collect();
            (ast.exprs.iter().enumerate())
                .filter_map(|(i, e)| match e {
                    Expr::Ident(n) if !callees.contains(&ExprId(i as u32)) => Some(n.as_str()),
                    _ => None,
                })
                .collect()
        })
    }
}

/// The declarations read as a value that fit a recorded face.
fn face_names<'a>(c: &Checker, ast: &'a Ast, value_reads: &mut ValueReads<'a>) -> Vec<String> {
    if c.boxed_callees.faces.is_empty() {
        return Vec::new();
    }
    let read = value_reads.names(ast);
    (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl { name, .. } if read.contains(name.as_str()) => Some(name.clone()),
            _ => None,
        })
        .filter(|n| fits_face(c, n))
        .collect()
}

/// Check the shell `shell` already declared at its new construction
/// site `site`; a shell that does not check there keeps no site.
fn check_at(c: &mut Checker, ast: &Ast, shell: &str, site: ExprId) -> bool {
    let saved_errors = c.errors.len();
    let checked = crate::check_type_of_fn::check_closure_body(c, ast, site, shell, Vec::new());
    if checked.is_ok() && c.errors.len() == saved_errors {
        return true;
    }
    c.errors.truncate(saved_errors);
    false
}

/// Can a slot of a recorded face hold the declaration `name`: does
/// its parameter list lead the face's?
fn fits_face(c: &Checker, name: &str) -> bool {
    let Some(Type::Function(ps, _)) = c.globals.get(name) else {
        return false;
    };
    (c.boxed_callees.faces.iter()).any(|f| ps.len() <= f.len() && f[..ps.len()] == ps[..])
}
