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
//! undefined until it is set.

use std::collections::HashMap;

use crate::ast::closure_tdz_flag::var_flag::{
    incr_from_sentinel, read_through, set_flag, set_on_write,
};
use crate::ast::desugar_generators_tdz_flag::Site;
use crate::ast::{Ast, Expr, ExprId, Stmt, UNDEF_SLOT_MARKER};

use super::flag_name::FlagNames;
use super::guard::{self, Gate};

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Num,
    Bool,
}

impl Kind {
    fn undefined(self) -> String {
        match self {
            Kind::Num => format!("{UNDEF_SLOT_MARKER}number"),
            Kind::Bool => "undefined".to_string(),
        }
    }
}

/// How one scalar `var`'s sites say undefined.
pub(super) enum Plan {
    Counter(String),
    Seeded,
    Flag(String),
}

/// The typed `var`s initialized at their import whose slot is a
/// `number` or a `boolean`.
pub(super) fn scalar_vars(ast: &Ast) -> HashMap<String, Kind> {
    crate::ast::stmts_flat(&ast.stmts)
        .into_iter()
        .filter_map(|s| match s {
            Stmt::LetDecl {
                name,
                type_ann: Some(ann),
                ..
            } if ast.deferred_var(name) => match ann.as_str() {
                "number" => Some((name.clone(), Kind::Num)),
                "boolean" => Some((name.clone(), Kind::Bool)),
                _ => None,
            },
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
        (_, false, _) => Plan::Counter(kind.undefined()),
        (Kind::Num, true, _) => Plan::Seeded,
        (Kind::Bool, true, Some(flag)) => Plan::Flag(fresh.ns_var(flag)),
        (Kind::Bool, true, None) => Plan::Flag(fresh.fresh(name)),
    }
}

/// What one site becomes under `plan`.
pub(super) fn rewrite(ast: &mut Ast, plan: &Plan, site: Site, name: &str, gate: &Gate<'_>) {
    match (plan, site) {
        (Plan::Counter(u), site) => guard::read_undefined(ast, site, name, gate, u),
        (Plan::Seeded, Site::Incr { node, .. }) => incr_from_sentinel(ast, node, name),
        (Plan::Seeded, _) => {}
        (Plan::Flag(flag), Site::Read(e)) => read_through(ast, e, flag, name, "undefined"),
        (Plan::Flag(flag), Site::Write { assign, .. }) => set_on_write(ast, assign, flag, name),
        (Plan::Flag(flag), Site::Incr { node, .. }) => {
            let incr = ast.exprs[node.0 as usize].clone();
            let right = ast.add_expr(incr);
            let left = set_flag(ast, flag);
            ast.exprs[node.0 as usize] = Expr::Sequence { left, right };
        }
    }
}

/// The statements a plan adds at the program's head.
pub(super) fn head(ast: &mut Ast, plan: &Plan) -> Option<Stmt> {
    let Plan::Flag(flag) = plan else {
        return None;
    };
    let init = ast.add_expr(Expr::Bool(false));
    Some(Stmt::LetDecl {
        mutable: true,
        name: flag.clone(),
        type_ann: Some("boolean".into()),
        init,
        is_var: false,
    })
}

/// What a plan runs right after the initializing write, beside the
/// counter's set.
pub(super) fn after_init(ast: &mut Ast, plan: &Plan) -> Option<Stmt> {
    let Plan::Flag(flag) = plan else {
        return None;
    };
    Some(Stmt::Expr(set_flag(ast, flag)))
}

/// A seeded `number`'s slot takes the sentinel right after its
/// top-level declaration, which reserves the slot and runs nothing.
pub(super) fn seed(ast: &mut Ast, stmts: &mut [Stmt], name: &str) {
    let init = ast.deferred_inits[name];
    let target = ast.add_expr(Expr::Ident(name.to_string()));
    let value = ast.add_expr(Expr::Ident(format!("{UNDEF_SLOT_MARKER}number")));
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
