//! Method names unrelated classes share, and the defaults each owner
//! binds itself.
//!
//! The by-name pad table serves a receiver the AST cannot resolve, so
//! it drops a name whose owners' defaults disagree (`apply_args`), and
//! a call that leaves such a parameter out used to be refused. The
//! static class of a class-typed receiver is known to the checker and
//! the lowering, though, and every body the call can reach is told
//! apart there: the call admits an omitted (or `undefined`) argument at
//! a position where every owner binds one, and the lowering hands each
//! body its own literal default (§10.2.11).
//!
//! A position qualifies when every row of the name at that parameter
//! count carries a literal default ([`DfltLit`]) or an absent one (an
//! optional parameter, or a default its body binds behind a guard),
//! and the rows of one hierarchy agree on it: a call through a vtable
//! slot hands every row of the hierarchy the same argument list.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::super::{Ast, ExprId, Param, Stmt, apply_args::same_literal, is_absent_default};
use crate::ssa_lower_boxed_entry::DfltLit;

/// Every class-method row of a shared name, keyed by its declaration
/// name (`__cm_<C>__<m>`).
#[derive(PartialEq, Debug, Clone, Default)]
pub(crate) struct ContestedDefaults {
    rows: HashMap<String, Row>,
    /// Per call, by its callee, the positions where the checker read a
    /// written `undefined` as the global binding, left to the body's
    /// default.
    written: HashMap<ExprId, Vec<usize>>,
}

/// One row: its own literal defaults, and what its group admits.
#[derive(PartialEq, Debug, Clone)]
pub(crate) struct Row {
    /// The row's literal default per user position.
    own: Vec<Option<ExprId>>,
    /// Whether every row of the group binds an omitted argument here.
    binds: Vec<bool>,
    /// Whether some row of the group binds a literal here.
    literal: Vec<bool>,
}

impl ContestedDefaults {
    /// The row `decl` names; a monomorph spelling (`…$$<suffix>`) reads
    /// the row it was cloned from.
    pub(crate) fn row(&self, decl: &str) -> Option<&Row> {
        (self.rows.get(decl)).or_else(|| self.rows.get(decl.split_once("$$")?.0))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The positions of call `eid` the checker left to the body.
    pub(crate) fn written(&self, eid: ExprId) -> &[usize] {
        self.written.get(&eid).map_or(&[], Vec::as_slice)
    }

    /// Take the checker's written-`undefined` positions.
    pub(crate) fn admit_written(&mut self, written: HashMap<ExprId, Vec<usize>>) {
        self.written = written;
    }
}

impl Row {
    /// The number of user parameters.
    pub(crate) fn arity(&self) -> usize {
        self.own.len()
    }

    /// Whether a call may leave position `i` to the body's own default.
    pub(crate) fn binds(&self, i: usize) -> bool {
        self.binds.get(i).copied().unwrap_or(false)
    }

    /// Whether some body binds a literal at `i` the call has to supply.
    pub(crate) fn literal(&self, i: usize) -> bool {
        self.binds(i) && self.literal.get(i).copied().unwrap_or(false)
    }

    /// This row's literal default at `i`, if it has one.
    pub(crate) fn own(&self, i: usize) -> Option<ExprId> {
        self.own.get(i).copied().flatten()
    }
}

/// The rows of every method name two unrelated classes declare at one
/// parameter count, when the call may leave some position to the body.
/// A program with no such name gets an empty table, which every reader
/// tests first.
pub(crate) fn collect(ast: &Ast) -> ContestedDefaults {
    let mut out = ContestedDefaults::default();
    for ((_, n), rows) in groups(ast) {
        let roots: BTreeSet<&str> = rows.iter().map(|r| r.0).collect();
        if n == 0 || roots.len() < 2 || rows.iter().any(|r| r.2.iter().any(|p| p.is_rest)) {
            continue;
        }
        let binds: Vec<bool> = (0..n)
            .map(|i| position_binds(ast, &rows, &roots, i))
            .collect();
        if !binds.contains(&true) {
            continue;
        }
        let own = |ps: &[&Param]| -> Vec<Option<ExprId>> {
            (ps.iter())
                .map(|p| p.default.filter(|d| DfltLit::of_default(ast, *d).is_some()))
                .collect()
        };
        let literal: Vec<bool> = (0..n)
            .map(|i| rows.iter().any(|r| own(&r.2)[i].is_some()))
            .collect();
        for (_, decl, ps) in &rows {
            let row = Row {
                own: own(ps),
                binds: binds.clone(),
                literal: literal.clone(),
            };
            out.rows.insert(decl.to_string(), row);
        }
    }
    out
}

/// Each row of a group: its hierarchy's root, its declaration name,
/// and its user parameters.
type Group<'a> = Vec<(&'a str, &'a str, Vec<&'a Param>)>;

/// The instance method rows of every name more than one class
/// declares (`Ast::method_owners`), by name and parameter count.
fn groups(ast: &Ast) -> BTreeMap<(&str, usize), Group<'_>> {
    let owners = owners(ast);
    let mut groups: BTreeMap<(&str, usize), Group> = BTreeMap::new();
    for s in &ast.stmts {
        let Stmt::FnDecl { name, params, .. } = s else {
            continue;
        };
        // a monomorph spelling (`…$$<suffix>`) reads its original's owner
        let base = name.split_once("$$").map_or(name.as_str(), |(b, _)| b);
        let Some(&(class, m)) = owners.get(base) else {
            continue;
        };
        if m == "ctor" || params.first().is_none_or(|p| p.name != "__this") {
            continue;
        }
        let user: Vec<&Param> = (params[1..].iter())
            .filter(|p| p.name != "__torajs_argv")
            .collect();
        let entry = groups.entry((m, user.len())).or_default();
        entry.push((root(ast, class), name.as_str(), user));
    }
    groups
}

/// The class and method each `__cm_<C>__<m>` declaration of a shared
/// name belongs to. A class name may itself contain `__`, so of two
/// readings of one spelling the longer class wins; a generator
/// machine's `next` is the desugar's, never a user call's.
fn owners(ast: &Ast) -> HashMap<String, (&str, &str)> {
    let mut out: HashMap<String, (&str, &str)> = HashMap::new();
    for (m, classes) in &ast.method_owners {
        for c in classes
            .iter()
            .filter(|c| !c.starts_with(crate::ast::desugar_names::GEN_CLASS))
        {
            let e = (out.entry(format!("__cm_{c}__{m}"))).or_insert((c, m));
            if c.len() > e.0.len() {
                *e = (c, m);
            }
        }
    }
    out
}

/// Whether every row binds position `i` itself, each hierarchy with one
/// default.
fn position_binds(ast: &Ast, rows: &Group<'_>, roots: &BTreeSet<&str>, i: usize) -> bool {
    let bound = |p: &Param| {
        p.default
            .is_some_and(|d| DfltLit::of_default(ast, d).is_some() || is_absent_default(ast, d))
    };
    if !rows.iter().all(|r| bound(r.2[i])) {
        return false;
    }
    roots.iter().all(|root| {
        let mut tree = rows.iter().filter(|r| r.0 == *root).map(|r| r.2[i].default);
        let Some(Some(first)) = tree.next() else {
            return false;
        };
        tree.all(|d| d.is_some_and(|d| d == first || same_literal(ast, d, first)))
    })
}

/// The topmost declared ancestor of `class`.
fn root<'a>(ast: &'a Ast, class: &'a str) -> &'a str {
    let mut c = class;
    while let Some(Some(p)) = ast.class_parents.get(c) {
        if !ast.class_parents.contains_key(p) {
            break;
        }
        c = p;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_class_owns_the_spelling() {
        let mut ast = Ast::default();
        let owners = |cs: &[&str]| cs.iter().map(|c| c.to_string()).collect();
        (ast.method_owners).insert("B__m".into(), owners(&["A", "X"]));
        (ast.method_owners).insert("m".into(), owners(&["A__B", "Y"]));
        (ast.method_owners).insert("next".into(), owners(&["__Gen%0", "Z"]));
        let o = super::owners(&ast);
        assert_eq!(o.get("__cm_A__B__m"), Some(&("A__B", "m")));
        assert_eq!(o.get("__cm_X__B__m"), Some(&("X", "B__m")));
        assert_eq!(o.get("__cm___Gen%0__next"), None);
    }

    #[test]
    fn a_subclass_shares_its_root() {
        let mut ast = Ast::default();
        ast.class_parents.insert("A".into(), None);
        ast.class_parents.insert("B".into(), Some("A".into()));
        ast.class_parents.insert("E".into(), Some("Error".into()));
        assert_eq!(root(&ast, "B"), "A");
        assert_eq!(root(&ast, "E"), "E");
    }
}
