//! The binding-declaration arm of the statement walk.

use super::super::json_seed::AnyStore;
use super::super::{Analysis, Scope, SlotKeyId};
use crate::ast::ExprId;
use crate::ast::type_ann::alias::alias_target;
use crate::ast::type_ann::{array, kw};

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
        self.store_seed(init, (key, true), |_| {
            type_ann.map(str::to_string).into_iter().collect()
        });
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
        if array::suffix_array_elem(ann).is_some()
            || super::super::alias::named_ref(ann).is_some_and(|(_, depth)| depth > 0)
        {
            self.escape_only_seeds.push(key);
            return;
        }
        if seen.iter().any(|s| s == ann) {
            return;
        }
        seen.push(ann.to_string());
        if let Some(face) = self.respelled(ann) {
            return self.escape_cells(key, &face, seen);
        }
        for (fname, fann) in self.object_fields(ann) {
            let fk = self.keys.field(key, &fname);
            self.escape_cells(fk, &fann, seen);
        }
    }

    /// A catch parameter `p` annotated with an array type `ann` binds
    /// the thrown value out of an `any` box, as the cell the throw site
    /// handed over, so its class holds what the any side holds. The
    /// lowering asks for the parameter by name alone
    /// (`num_width_local_key`); a catch binding keeps its name from
    /// being keyed per declaration, so `resolve` lands on that same key.
    /// The binding is known to be an array, so the seed is also the
    /// container evidence the alias edges out of it wait on.
    pub(super) fn typed_catch_seed(&mut self, p: &str, ann: &str, scope: &Scope) {
        let ann = crate::ast::type_ann::nullish::strip_nullish(ann).trim();
        let face = self.respelled(ann).unwrap_or_else(|| ann.to_string());
        if array::suffix_array_elem(&face).is_some()
            && let Some(k) = self.resolve(p, scope)
        {
            self.escape_only_seeds.push(k);
            self.mark_containerish(k);
        }
    }

    /// `ann` in the spelling `escape_cells` reads: `Array<T>` and
    /// `ReadonlyArray<T>` as `T[]`, a bare type alias (`type Nums =
    /// number[]`) as the type it names.
    fn respelled(&self, ann: &str) -> Option<String> {
        let generic = ["Array", "ReadonlyArray"]
            .into_iter()
            .find_map(|head| array::generic_args(ann, head));
        if let Some(elem) = generic {
            return Some(format!("{}[]", elem.trim()));
        }
        // only a bare name can be an alias; primitives skip the scan
        let bare = ann
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$');
        if !bare
            || matches!(
                ann,
                kw::NUMBER | kw::STRING | kw::BOOLEAN | kw::BIGINT | kw::ANY | kw::UNKNOWN
            )
        {
            return None;
        }
        self.ast.stmts.iter().find_map(|s| match s {
            crate::ast::Stmt::TypeDecl {
                name,
                type_params,
                fields,
                ..
            } if name == ann && type_params.is_empty() => alias_target(fields).map(str::to_string),
            _ => None,
        })
    }

    /// The seeds a store of `value` into the binding `key` plants: an
    /// `any` value asserted to a type takes that type's faces, any other
    /// `any` value the binding's declared ones (`anns`, asked only then),
    /// and every other value the `any` parts it holds.
    ///
    /// A store into a binding that already holds a value (`decl` false)
    /// takes only the asserted type's array faces: the object it may be
    /// handed back is often one the program built (a thrown literal),
    /// whose layout the binding shares as long as no number face of the
    /// binding's class is widened apart from it.
    pub(in super::super) fn store_seed(
        &mut self,
        value: ExprId,
        (key, decl): (SlotKeyId, bool),
        anns: impl FnOnce(&Self) -> Vec<String>,
    ) {
        // `e as any` names no face: a store into an existing binding
        // takes the binding's own, a declaration none
        let store = match self.any_store(value) {
            Some(AnyStore::Asserted(a)) if !decl && kw::is_any_or_unknown(a.trim()) => {
                Some(AnyStore::Any)
            }
            s => s,
        };
        match store {
            Some(AnyStore::Asserted(ann)) if decl => self.any_binding_seed(value, key, &ann),
            Some(AnyStore::Asserted(ann)) => {
                if !self.is_idle(value) {
                    self.escape_cells(key, &ann, &mut Vec::new());
                }
                for a in anns(self) {
                    self.any_member_seed(value, key, &a);
                }
            }
            Some(AnyStore::Any) => {
                for ann in anns(self) {
                    self.any_binding_seed(value, key, &ann);
                }
            }
            None => {
                for ann in anns(self) {
                    self.any_member_seed(value, key, &ann);
                }
            }
        }
    }
}
