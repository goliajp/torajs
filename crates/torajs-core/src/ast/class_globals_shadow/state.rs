//! The state the shadow-aware class reference rewrite carries down
//! its walk.

use super::super::Stmt;
use super::super::class_globals_shadow_decls::collect_block_decls;
use std::collections::HashSet;

/// What the rewrite can still see at one point: the class names in
/// scope, plus at most one self-alias.
///
/// The alias is a named class EXPRESSION's own name. §15.7.14 step 3
/// binds a class's name inside the class scope for both halves of the
/// grammar, but only the declaration half spells that binding with
/// the name the source wrote — an expression carries a synth binding
/// (`__ClassExpr%<id>`) with the user's spelling parked in
/// `class_expr_display_names`, so its body's `C` matches no known
/// class and reaches the checker as an unknown identifier. Carrying
/// the pair here is what lets the body see it, under exactly the
/// shadowing the declaration half already gets.
#[derive(Clone)]
pub(super) struct Shadow {
    pub(super) active: HashSet<String>,
    /// (spelling in the source, name it denotes).
    pub(super) alias: Option<(String, String)>,
    /// Keep descending even with nothing to rewrite yet — the
    /// self-name pass starts with an empty state and is looking for
    /// the class expressions that fill it in.
    pub(super) scanning: bool,
}

impl Shadow {
    pub(super) fn is_empty(&self) -> bool {
        self.active.is_empty() && self.alias.is_none() && !self.scanning
    }

    /// The name this one denotes, if any. The alias wins: the class's
    /// own binding lives in a scope inside every other, so it shadows
    /// a same-named class declared outside.
    pub(super) fn rename(&self, n: &str) -> Option<String> {
        if let Some((from, to)) = &self.alias
            && from == n
        {
            return Some(to.clone());
        }
        if self.active.contains(n) {
            return Some(format!("__class_{n}"));
        }
        None
    }

    /// This one as seen from inside a block scope written as
    /// `stmts` — whatever that block declares, it owns.
    pub(super) fn in_block(&self, stmts: &[Stmt]) -> Shadow {
        let mut declared = HashSet::new();
        collect_block_decls(stmts, &mut declared);
        self.without(&declared)
    }

    /// This one with a single name rebound.
    pub(super) fn without_one(&self, name: &str) -> Shadow {
        self.without(&std::iter::once(name.to_string()).collect())
    }

    /// Drop whatever the given names rebind.
    pub(super) fn without(&self, declared: &HashSet<String>) -> Shadow {
        Shadow {
            active: self.active.difference(declared).cloned().collect(),
            alias: self
                .alias
                .as_ref()
                .filter(|(from, _)| !declared.contains(from))
                .cloned(),
            scanning: self.scanning,
        }
    }
}
