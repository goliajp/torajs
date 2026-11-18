//! The keys the walk gives the expressions the shadow census writes a
//! heap member through, and the receivers of the heap member reads the
//! checker typed `any` for such a store (`ShadowFacts::store_sites`,
//! `ShadowFacts::heap_reads`). Their alias classes tell a holder a
//! store reaches apart from one that only shares the member's name.
//!
//! A program with no such read keys nothing here. With the alias-class
//! report on (`alias_view`), the walk also notes what the report needs
//! to judge a class: the function each key was taken in, the values
//! the checker types `any` that enter a class, and the arguments handed
//! to a callee the walk does not follow.

use super::{Analysis, Scope, SlotKeyId};
use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::id_hash::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct AliasNotes {
    /// The expressions whose keys the walk records.
    pub(super) care: HashSet<ExprId>,
    pub(super) keys: HashMap<ExprId, SlotKeyId>,
    /// Whether the report is on for this program.
    pub(super) report: bool,
    /// The function each recorded key was taken in.
    pub(super) fns: HashMap<ExprId, String>,
    /// The keys of values the checker types `any`.
    pub(super) unknown: Vec<SlotKeyId>,
    /// The keys of arguments handed to a callee the walk does not
    /// follow: (key, call, what the callee is).
    pub(super) escapes: Vec<(SlotKeyId, ExprId, String)>,
}

impl AliasNotes {
    pub(super) fn of(ast: &Ast) -> Self {
        let care = care(ast);
        let report = !care.is_empty() && super::alias_view::on();
        AliasNotes {
            care,
            report,
            ..Default::default()
        }
    }
}

/// The expressions whose keys the walk records: empty unless some heap
/// member read was typed `any` for a store.
fn care(ast: &Ast) -> HashSet<ExprId> {
    let facts = &ast.accessor_field_names.shadowed;
    if facts.heap_reads.is_empty() {
        return HashSet::default();
    }
    let reads = facts.heap_reads.iter().map(|(_, obj, _)| *obj);
    let stores = facts.store_sites.iter().filter_map(|s| s.recv);
    reads.chain(stores).collect()
}

impl Analysis<'_> {
    /// Record the key the walk gave `eid`, when it is cared about.
    #[inline]
    pub(super) fn note_alias_key(&mut self, eid: ExprId, k: SlotKeyId, scope: &Scope) {
        if self.alias.care.is_empty() {
            return;
        }
        if self.alias.care.contains(&eid) {
            self.alias.keys.insert(eid, k);
            self.note_alias_fn(eid, scope);
        }
        if self.alias.report && self.expr_types.get(&eid) == Some(&crate::check::Type::Any) {
            self.alias.unknown.push(k);
        }
    }

    /// A cared expression the walk reaches without keying it (a read of
    /// a member no width asks about) is keyed the way `width_of` keys a
    /// read.
    pub(super) fn walk_alias_key(&mut self, eid: ExprId, scope: &Scope) {
        if self.alias.keys.contains_key(&eid) || !self.alias.care.contains(&eid) {
            return;
        }
        if let Some(k) = self.container_key_lookup(eid, scope) {
            self.alias.keys.insert(eid, k);
            self.note_alias_fn(eid, scope);
        }
    }

    fn note_alias_fn(&mut self, eid: ExprId, scope: &Scope) {
        if self.alias.report {
            (self.alias.fns).insert(eid, scope.fn_name.to_string());
        }
    }

    /// The arguments of the call `eid` the walk did not bind to a
    /// callee's parameters (`resolved` false): each class they enter
    /// escapes, unless the callee is a method some class declares.
    pub(super) fn note_call_escapes(
        &mut self,
        (eid, callee): (ExprId, ExprId),
        args: &[ExprId],
        resolved: bool,
        scope: &Scope,
    ) {
        if !self.alias.report || resolved {
            return;
        }
        let kind = match self.ast.get_expr(callee) {
            Expr::Member { name, .. } => {
                let suffix = format!("__{name}");
                let declared =
                    (self.fn_params.keys()).any(|f| f.starts_with("__cm_") && f.ends_with(&suffix));
                if declared {
                    return;
                }
                format!("builtin:{name}")
            }
            _ => "no-callee".to_string(),
        };
        for a in args {
            if let Some(k) = self.container_key_lookup(*a, scope) {
                (self.alias.escapes).push((k, eid, kind.clone()));
            }
        }
    }
}
