//! The binding-declaration arm of the statement walk.

use super::super::{Analysis, Scope, SlotKeyId};
use crate::ast::ExprId;

impl Analysis<'_> {
    /// What a binding declaration contributes: the slot's own width
    /// constraint plus every hookup its annotation and initializer
    /// imply. Split out of `walk_stmt` — it is the one arm that
    /// touches five of the analysis's channels at once.
    pub(super) fn walk_let_decl(
        &mut self,
        name: &str,
        type_ann: Option<&str>,
        init: ExprId,
        scope: &Scope,
    ) {
        let w = self.flow(init, scope);
        let key = self.declare_binding(name, init, scope);
        // D5 — a binding annotated with a cyclic alias joins the
        // alias's nominal field-width point; F1 — one annotated with
        // a fn-type joins the spelling's signature class.
        if let Some(ann) = type_ann {
            self.alias_ann_union(key, ann);
            self.fnsig_ann_union(key, ann);
            // W-ESC — any-annotated binding is an escape sink
            // (escape.rs).
            self.seed_any_face(key, ann, true);
        }
        if let Some(ann) = self.asserted_any_ann(init) {
            self.any_binding_seed(init, key, &ann);
        } else if let Some(ann) = type_ann
            && self.expr_types.get(&init) == Some(&crate::check::Type::Any)
        {
            self.any_binding_seed(init, key, ann);
        } else if let Some(ann) = type_ann {
            self.any_member_seed(init, key, ann);
        }
        self.add_constraint(key, w);
        if type_ann.is_none() {
            self.seed_new_face(key, init, true, scope);
        }
        self.alias_guarded(key, init, scope);
        self.fn_value_flow(key, init, scope);
        self.seed_builtin_value_ret(key, init);
        self.walk_expr(init, scope);
    }

    /// An `any` value bound to, or assigned into, the binding `key`
    /// annotated `ann`: its number faces are cast as an object read
    /// off the any side is (`any_object_seed`), and an array or object
    /// face escapes the binding's class (W-ESC), since the value is the
    /// one the any side holds (`const s: string[] = r`, `r` a split on
    /// an `any` receiver; `const c: Cfg = JSON.parse(t)`): the binding
    /// shares that cell with boxed slots, so `s === r` and a write
    /// through either is seen through the other, and so are the arrays
    /// an object holds (`c.items.map(cb)` hands `cb` whatever the any
    /// side left there).
    pub(super) fn any_binding_seed(&mut self, site: ExprId, key: SlotKeyId, ann: &str) {
        self.any_object_seed(site, key, ann);
        if !self.is_idle(site) {
            self.escape_cells(key, ann, &mut Vec::new());
        }
    }

    /// Escape the slot `key` of type `ann` when it holds an array, and
    /// every array field below it when it holds an object, at any depth.
    fn escape_cells(&mut self, key: SlotKeyId, ann: &str, seen: &mut Vec<String>) {
        let ann = crate::ast::type_ann::nullish::strip_nullish(ann).trim();
        if super::super::alias::named_ref(ann).is_some_and(|(_, depth)| depth > 0) {
            self.escape_only_seeds.push(key);
            return;
        }
        if seen.iter().any(|s| s == ann) {
            return;
        }
        seen.push(ann.to_string());
        for (fname, fann) in self.object_fields(ann) {
            let fk = self.keys.field(key, &fname);
            self.escape_cells(fk, &fann, seen);
        }
    }
}
