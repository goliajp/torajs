//! A candidate's `number` / `boolean` typed `var`. §16.2.1.6.4 binds it
//! to undefined when the module is instantiated, and its slot has no
//! bit pattern for that, so how a read says undefined depends on what
//! else writes the binding.
//!
//! Only the import writes it: a read becomes `counter >= k ? x : u`
//! off its evaluation function's counter, `u` the F64 sentinel for a
//! `number` (which keeps the read typed) or `undefined`.
//!
//! Something else writes it too (`x = v`, `x++`), and may do so before
//! the import, so the counter no longer tells. A `number` takes an F64
//! slot that holds the sentinel from the program's head: it is written
//! there right after the declaration, and every read reads the slot.
//! A `boolean` takes a flag every write sets, and a read becomes
//! `flag ? b : undefined`.
//!
//! A namespace object names it: the object is built at program start,
//! and its field is a cell over the slot that reads it on every access,
//! so an import cycle can read it there before the import writes it.
//! The cell reads the slot, not the counter, so a `number` is seeded
//! the same way, and a `boolean` takes a flag under the spelling the
//! cell finds it by (`NS_VAR_FLAG_PREFIX`), off which the cell reads
//! undefined until it is set. A `var` of any other width a namespace
//! object names takes that flag too, set by the initializing write and
//! every other one: the undefined cell its slot is seeded with is one
//! the namespace field's cell would hand out as a value. Its own reads
//! read the seeded slot, as they do when no namespace object names it.

use std::collections::HashMap;

use crate::ast::closure_tdz_flag::var_flag::{
    incr_from_sentinel, read_through, set_flag, set_on_write,
};
use crate::ast::desugar_generators_tdz_flag::Site;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};

use super::flag_name::FlagNames;
use super::guard::{self, Gate};

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Num,
    Bool,
    /// a `string` or pointer-shaped one a namespace object names, its
    /// slot seeded with its width's undefined cell
    Cell,
}

impl Kind {
    fn undefined(self) -> Expr {
        match self {
            Kind::Num => Expr::UndefSlot(kw::NUMBER.to_string()),
            Kind::Bool | Kind::Cell => Expr::Ident("undefined".to_string()),
        }
    }
}

/// How one scalar `var`'s sites say undefined.
pub(super) enum Plan {
    Counter(Expr),
    Seeded,
    Flag(String),
    /// a flag only the namespace field's cell reads
    Marked(String),
}

/// The typed `var`s initialized at their import whose slot is a
/// `number` or a `boolean`, and those of another width a namespace
/// object names.
pub(super) fn scalar_vars(ast: &Ast) -> HashMap<String, Kind> {
    let on_ns = |n: &str| {
        (ast.ns_binding_fields.iter()).any(|v| matches!(ast.get_expr(*v), Expr::Ident(x) if x == n))
    };
    crate::ast::stmts_flat(&ast.stmts)
        .into_iter()
        .filter_map(|s| match s {
            Stmt::LetDecl { name, type_ann, .. } if ast.deferred_var(name) => {
                let kind = match type_ann.as_deref() {
                    Some(kw::NUMBER) => Kind::Num,
                    Some(kw::BOOLEAN) => Kind::Bool,
                    _ if !on_ns(name) => return None,
                    _ => Kind::Cell,
                };
                Some((name.clone(), kind))
            }
            _ => None,
        })
        .collect()
}

/// The plan for binding `i`, from its reads and updates (`sites`),
/// every write the walk found besides the initializing ones, and,
/// when a namespace object names it, the flag its cell reads
/// (`ns_flag`).
pub(super) fn plan(
    kind: Kind,
    (i, name, ns_flag): (usize, &str, Option<String>),
    sites: &[Site],
    writes: &[(usize, Site)],
    fresh: &mut FlagNames,
) -> Plan {
    let written =
        writes.iter().any(|(j, _)| *j == i) || sites.iter().any(|s| matches!(s, Site::Incr { .. }));
    match (kind, written || ns_flag.is_some(), ns_flag) {
        (Kind::Cell, _, flag) => {
            Plan::Marked(fresh.ns_var(flag.expect("dyn_init_tdz: a namespace object names it")))
        }
        (_, false, _) => Plan::Counter(kind.undefined()),
        (Kind::Num, true, _) => Plan::Seeded,
        (_, true, Some(flag)) => Plan::Flag(fresh.ns_var(flag)),
        (_, true, None) => Plan::Flag(fresh.fresh(name)),
    }
}

/// What one site becomes under `plan`.
pub(super) fn rewrite(ast: &mut Ast, plan: &Plan, site: Site, name: &str, gate: &Gate<'_>) {
    match (plan, site) {
        (Plan::Counter(u), site) => guard::read_undefined(ast, site, name, gate, u),
        (Plan::Seeded, Site::Incr { node, .. }) => incr_from_sentinel(ast, node, name),
        (Plan::Seeded, _) | (Plan::Marked(_), Site::Read(_)) => {}
        (Plan::Flag(flag), Site::Read(e)) => {
            read_through(ast, e, flag, name, &Expr::Ident("undefined".to_string()))
        }
        (Plan::Flag(flag) | Plan::Marked(flag), Site::Write { assign, .. }) => {
            set_on_write(ast, assign, flag, name)
        }
        (Plan::Flag(flag) | Plan::Marked(flag), Site::Incr { node, .. }) => {
            let incr = ast.exprs[node.0 as usize].clone();
            let right = ast.add_expr(incr);
            let left = set_flag(ast, flag);
            ast.exprs[node.0 as usize] = Expr::Sequence { left, right };
        }
    }
}

/// The statements a plan adds at the program's head.
pub(super) fn head(ast: &mut Ast, plan: &Plan) -> Option<Stmt> {
    let (Plan::Flag(flag) | Plan::Marked(flag)) = plan else {
        return None;
    };
    let init = ast.add_expr(Expr::Bool(false));
    Some(Stmt::LetDecl {
        mutable: true,
        name: flag.clone(),
        type_ann: Some(kw::boolean()),
        init,
        is_var: false,
    })
}

/// What a plan runs right after the initializing write, beside the
/// counter's set.
pub(super) fn after_init(ast: &mut Ast, plan: &Plan) -> Option<Stmt> {
    let (Plan::Flag(flag) | Plan::Marked(flag)) = plan else {
        return None;
    };
    Some(Stmt::Expr(set_flag(ast, flag)))
}

/// A seeded `number`'s slot takes the sentinel right after its
/// top-level declaration, which reserves the slot and runs nothing.
pub(super) fn seed(ast: &mut Ast, stmts: &mut [Stmt], name: &str) {
    let init = ast.deferred_inits[name];
    let target = ast.add_expr(Expr::Ident(name.to_string()));
    let value = ast.add_expr(Expr::UndefSlot(kw::NUMBER.to_string()));
    let set = Stmt::Expr(ast.add_expr(Expr::Assign { target, value }));
    let placed = stmts
        .iter_mut()
        .any(|s| place_after_decl(s, name, init, &set));
    assert!(
        placed,
        "dyn_init_tdz: `{name}` has no top-level declaration"
    );
}

fn place_after_decl(s: &mut Stmt, name: &str, init: ExprId, set: &Stmt) -> bool {
    match s {
        Stmt::LetDecl {
            name: n, init: i, ..
        } if n == name && *i == init => {
            crate::ast::closure_tdz_flag::wrap(s, |d| vec![d, set.clone()]);
            true
        }
        Stmt::Multi(v) => v.iter_mut().any(|c| place_after_decl(c, name, init, set)),
        _ => false,
    }
}
