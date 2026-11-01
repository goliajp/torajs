//! §16.2.1.5.3 / §9.1.1.1.6 — a dynamic-import candidate's `let` /
//! `const` whose initialization runs at its import
//! (`Ast::deferred_inits`) is in its dead zone until then.
//!
//! The binding keeps its typed top-level slot; this pass gives it a
//! runtime initialised-flag, `__dyninit_<x>`, declared `false` at the
//! program's head and set right after the initializing write in the
//! candidate's evaluation function. Every other reference to the
//! binding goes through it (`flag ? undefined : <raise>`, the guard
//! `closure_tdz_flag` mints) — anywhere in the program, by scope and
//! not by spelling — except what follows the initializing write in
//! the evaluation function, which runs only once it has. The
//! initializer itself, which the top-level declaration keeps for its
//! type, is not code of the top level, and runs where the write is.

use crate::ast::closure_tdz_flag::wrap;
use crate::ast::desugar_generators_tdz_flag::rewrite_site;
use crate::ast::desugar_with::walk::{stmt_children, stmt_children_ref, stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Stmt};

mod sites;
use sites::Sites;

impl Ast {
    /// Whether `target` is the binding a candidate's initialization at
    /// its import writes ([`Ast::init_writes`]).
    pub(crate) fn is_init_write_target(&self, target: ExprId) -> bool {
        self.init_writes
            .iter()
            .any(|w| matches!(self.get_expr(*w), Expr::Assign { target: t, .. } if *t == target))
    }
}

pub fn flag_dyn_init_tdz(ast: &mut Ast) {
    if ast.deferred_inits.is_empty() {
        return;
    }
    let mut writes: Vec<(String, ExprId, ExprId)> = ast
        .init_writes
        .iter()
        .filter_map(|w| match ast.get_expr(*w) {
            Expr::Assign { target, value } => match ast.get_expr(*target) {
                Expr::Ident(n) => Some((n.clone(), *w, *value)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    writes.sort();
    let mut stmts = std::mem::take(&mut ast.stmts);
    let mut flags: Vec<String> = Vec::new();
    for (name, write, init) in writes {
        assert_eq!(
            ast.deferred_inits.get(&name),
            Some(&init),
            "dyn_init_tdz: `{name}` lost its initializing write"
        );
        let mut sites = Sites {
            ast,
            name: &name,
            out: Vec::new(),
        };
        let found = stmts.iter().any(|s| top(&mut sites, s, write));
        assert!(
            found,
            "dyn_init_tdz: no evaluation function writes `{name}`"
        );
        let sites = sites.out;
        let flag = format!("__dyninit_{name}");
        for site in sites {
            rewrite_site(ast, site, &name, &flag);
        }
        let target = ast.add_expr(Expr::Ident(flag.clone()));
        let value = ast.add_expr(Expr::Bool(true));
        let mut set = Some(Stmt::Expr(ast.add_expr(Expr::Assign { target, value })));
        stmts.iter_mut().any(|s| set_after(s, write, &mut set));
        assert!(set.is_none(), "dyn_init_tdz: `{name}`'s flag has no place");
        flags.push(flag);
    }
    // the measure: one flag per binding initialized at its import
    assert_eq!(
        flags.len(),
        ast.deferred_inits.len(),
        "dyn_init_tdz: every deferred binding takes a flag"
    );
    let heads: Vec<Stmt> = flags
        .into_iter()
        .map(|flag| {
            let init = ast.add_expr(Expr::Bool(false));
            Stmt::LetDecl {
                mutable: true,
                name: flag,
                type_ann: Some("boolean".into()),
                init,
                is_var: false,
            }
        })
        .collect();
    stmts.splice(0..0, heads);
    ast.stmts = stmts;
}

/// One top-level statement: a deferred declaration's initializer is
/// skipped (it runs at the write), the evaluation function holding the
/// write is walked up to it, anything else whole. Answers whether the
/// write was met.
fn top(sites: &mut Sites<'_>, s: &Stmt, write: ExprId) -> bool {
    match s {
        Stmt::Multi(v) => v.iter().fold(false, |met, c| top(sites, c, write) || met),
        Stmt::LetDecl { name, init, .. } if sites.ast.deferred_inits.get(name) == Some(init) => {
            false
        }
        Stmt::FnDecl { body, .. } if body.iter().any(|b| holds(b, write)) => {
            until_list(sites, body, write)
        }
        other => {
            sites.stmt(other);
            false
        }
    }
}

fn until_list(sites: &mut Sites<'_>, list: &[Stmt], write: ExprId) -> bool {
    list.iter().any(|s| until(sites, s, write))
}

/// The references a statement makes before the write runs: what comes
/// after it in the evaluation function runs initialized, and the
/// `catch` around the body runs nothing of the module's.
fn until(sites: &mut Sites<'_>, s: &Stmt, write: ExprId) -> bool {
    match s {
        Stmt::Expr(e) if *e == write => {
            if let Expr::Assign { value, .. } = sites.ast.get_expr(write) {
                sites.expr(*value);
            }
            true
        }
        _ if !holds(s, write) => {
            sites.stmt(s);
            false
        }
        Stmt::Try { body, .. } => until_list(sites, body, write),
        _ => {
            for e in stmt_exprs(s) {
                sites.expr(e);
            }
            stmt_children_ref(s)
                .into_iter()
                .any(|c| until(sites, c, write))
        }
    }
}

fn holds(s: &Stmt, write: ExprId) -> bool {
    match s {
        Stmt::Expr(e) => *e == write,
        _ => stmt_children_ref(s).into_iter().any(|c| holds(c, write)),
    }
}

fn set_after(s: &mut Stmt, write: ExprId, set: &mut Option<Stmt>) -> bool {
    if matches!(s, Stmt::Expr(e) if *e == write) {
        let Some(set) = set.take() else {
            return false;
        };
        wrap(s, |w| vec![w, set]);
        return true;
    }
    stmt_children(s)
        .into_iter()
        .any(|c| set_after(c, write, set))
}
