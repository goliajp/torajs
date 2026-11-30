//! Number-face seeding for object-typed slots written an `any`
//! value. Runtime data (a parsed JSON text, a dynamic object's
//! properties) proves nothing about integrality, so every
//! number-domain face reachable from the slot's annotation (array
//! elements, named-type fields, nested) seeds F64; explicit `: i64` /
//! `: f64` spellings keep the user's choice (the lowering consumer
//! gates on the annotation, same discipline as W1).

use super::{Analysis, SlotKeyData, SlotKeyId};
use crate::ast::PropKey;
use crate::ast::type_ann::{array, kw, marker};
use crate::ast::{Expr, ExprId, Stmt};
use crate::ssa::id_hash::HashSet;

/// What [`Analysis::any_store`] finds a stored value to be.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum AnyStore {
    /// An `any` value, its face the slot's own.
    Any,
    /// An `any` value asserted to the type spelled here.
    Asserted(String),
}

/// `number`-domain spelling: `number` or absent (inference).
pub(super) fn number_domain(ann: Option<&str>) -> bool {
    matches!(ann, None | Some(kw::NUMBER))
}

impl<'a> Analysis<'a> {
    /// Seed the number-domain faces below the slot `key` of type
    /// `ann`: array elements, and the fields of an object type at any
    /// depth. A class has one layout, shared by every instance, so its
    /// fields seed on the class's own aggregation point (`Class(C)`),
    /// which the layout reads; a slot's own key would only widen a twin
    /// layout that no longer names the class.
    fn seed_number_faces(&mut self, key: SlotKeyId, ann: Option<&str>, seen: &mut HashSet<String>) {
        let Some(ann) = ann else { return };
        let ann = crate::ast::type_ann::nullish::strip_nullish(ann).trim();
        if let Some(elem) = array::suffix_array_elem(ann) {
            let ek = self.keys.elem(key);
            self.mark_containerish(key);
            self.mark_containerish(ek);
            if number_domain(Some(elem)) {
                self.add_container_constraint(ek, super::magnitude::f64_flow());
            }
            self.seed_number_faces(ek, Some(elem), seen);
            return;
        }
        // Named-type or object-type-literal spelling — seed each
        // field's face.
        if !seen.insert(ann.to_string()) {
            return;
        }
        let fields = self.object_fields(ann);
        if fields.is_empty() {
            return;
        }
        let holder = if self.ast.class_parents.contains_key(ann) {
            self.keys.class(ann)
        } else {
            key
        };
        self.mark_containerish(holder);
        for (fname, fann) in fields {
            let fk = self.keys.field(holder, &fname);
            if number_domain(Some(&fann)) {
                self.add_container_constraint(fk, super::magnitude::f64_flow());
            }
            self.seed_number_faces(fk, Some(&fann), seen);
        }
    }
}

impl Analysis<'_> {
    /// Seed the number-domain faces of the object type `ann` that the
    /// slot `key` is written an `any` value into. The write casts, and
    /// a cast may copy a dynamic object into a cell of the slot's
    /// layout (`ssa_lower_checked_cast::obj`): its property values are
    /// runtime data like JSON text, and a field narrowed past `number`
    /// would reject a fraction the annotation admits (RFC 20260922
    /// §4.4 item 1). A write at `site` in a body that never runs casts
    /// nothing.
    pub(super) fn any_object_seed(&mut self, site: ExprId, key: SlotKeyId, ann: &str) {
        if self.is_idle(site) {
            return;
        }
        let mut seen: HashSet<String> = HashSet::default();
        self.seed_number_faces(key, Some(ann), &mut seen);
    }

    /// The type an assertion out of `any` asserts (`v as P[]`): the
    /// binding or return it reaches casts the value into that type
    /// (`LowerCtx::cast_asserted_any`), so its faces seed as an `any`
    /// write's do.
    pub(super) fn asserted_any_ann(&self, e: ExprId) -> Option<String> {
        match self.any_store(e)? {
            AnyStore::Asserted(ann) => Some(ann),
            AnyStore::Any => None,
        }
    }

    /// Whether storing `e` stores an `any` value as it is: one typed
    /// `any`, or one asserted out of `any` (`v as T[]`, the assertion
    /// converting nothing), seen through a comma's right operand and
    /// either arm of a conditional, `??`, `&&` or `||`. An asserted arm
    /// wins over a plain `any` one: it names the face the store takes.
    /// Whatever the operands say, an expression typed `any` as a whole
    /// (`f as any` with `f` typed) is an `any` value.
    pub(super) fn any_store(&self, e: ExprId) -> Option<AnyStore> {
        let any = |x: &ExprId| self.expr_types.get(x) == Some(&crate::check::Type::Any);
        let arms = |l: ExprId, r: ExprId| match (self.any_store(l), self.any_store(r)) {
            (Some(AnyStore::Asserted(a)), _) | (_, Some(AnyStore::Asserted(a))) => {
                Some(AnyStore::Asserted(a))
            }
            (l, r) => l.or(r),
        };
        let whole = || any(&e).then_some(AnyStore::Any);
        match self.ast.get_expr(e) {
            Expr::As { expr, ty_ann } if !marker::is_nonnull(ty_ann) && any(expr) => {
                Some(AnyStore::Asserted(ty_ann.clone()))
            }
            Expr::As { expr, .. } | Expr::Sequence { right: expr, .. } => {
                self.any_store(*expr).or_else(whole)
            }
            Expr::Ternary {
                then_branch: l,
                else_branch: r,
                ..
            }
            | Expr::Nullish { lhs: l, rhs: r }
            | Expr::BinOp {
                op: crate::ast::BinOp::LAnd | crate::ast::BinOp::LOr,
                left: l,
                right: r,
            } => arms(*l, *r).or_else(whole),
            _ => whole(),
        }
    }

    /// Does `site` sit in a body no call can enter (`idle_bodies`)?
    pub(super) fn is_idle(&self, site: ExprId) -> bool {
        let (ast, retargets, types) = (self.ast, self.retargets, self.expr_types);
        (self.idle)
            .get_or_init(|| super::idle_bodies::IdleBodies::of(ast, retargets, types))
            .contains(site)
    }

    /// [`Self::any_object_seed`] for the members of the object literal
    /// `lit` written into the slot `key` of the object type `ann`: a
    /// member handed an `any` value is cast into the type the field
    /// declares (`ssa_lower_object_lit::declared`), at any depth of
    /// nested literals. Any other value seeds nothing.
    pub(super) fn any_member_seed(&mut self, lit: ExprId, key: SlotKeyId, ann: &str) {
        let Expr::ObjectLit { fields } = self.ast.get_expr(lit) else {
            return;
        };
        let declared = self.object_fields(crate::ast::type_ann::nullish::strip_nullish(ann).trim());
        for (name, v) in fields.clone() {
            let Some((_, fann)) = declared.iter().find(|(k, _)| *k == name) else {
                continue;
            };
            let fk = self.keys.field(key, &name);
            if self.expr_types.get(&v) == Some(&crate::check::Type::Any) {
                self.any_object_seed(v, fk, fann);
            } else {
                self.any_member_seed(v, fk, fann);
            }
        }
    }

    /// The annotation the program wrote for the field `name` of the
    /// receiver `obj`: a class instance's declaration, or the field the
    /// receiver's own written annotation declares
    /// (`ast_throw_info::written_ann`).
    pub(super) fn member_field_ann(
        &self,
        obj: ExprId,
        name: &str,
        scope: &super::Scope,
    ) -> Option<String> {
        if let Some(ann) =
            crate::ast_throw_info::class_field_ann(self.ast, self.expr_types, obj, name)
        {
            return Some(ann);
        }
        let binding = |n: &str| self.binding_anns(self.resolve(n, scope)?).pop();
        let class_of = |e| crate::ast_throw_info::class_of(self.expr_types, e);
        let owner = crate::ast_throw_info::written_ann(self.ast, obj, &binding, &class_of)?;
        let fields =
            self.object_fields(crate::ast::type_ann::nullish::strip_nullish(&owner).trim());
        (fields.into_iter())
            .find(|(k, _)| k.as_wtf8().as_bytes() == name.as_bytes())
            .map(|(_, a)| a)
    }

    /// The fields of the object type `ann`: an object type literal's,
    /// or a declared type's (a class's among them; a generic
    /// instance's with its type arguments written in).
    pub(super) fn object_fields(&self, ann: &str) -> Vec<(PropKey, String)> {
        let inline = crate::ast_collect_fn_closure_init::parse_inlobj_field_anns(ann)
            .map(|fs| fs.into_iter().map(|(f, a)| (PropKey::from(f), a)).collect());
        // the same declaration the cast at the write reads, so a field the
        // cast checks is one the walk seeds
        inline
            .or_else(|| crate::ast_throw_info::obj_cast::instance_fields(self.ast, ann))
            .unwrap_or_default()
    }

    /// The annotations the binding of slot `key` was declared with: the
    /// top level's `let`s by its name (a block's among them), or the
    /// `let`s and parameter of its function by its name. Every
    /// same-named `let` of a body shares the slot, so this answers each
    /// of them, a superset of the one declaration a cast reads at its
    /// write (`LowerCtx::binding_ann`).
    pub(super) fn binding_anns(&self, key: SlotKeyId) -> Vec<String> {
        let decl = |f: &str| {
            self.ast.stmts.iter().find_map(|s| match s {
                Stmt::FnDecl {
                    name, params, body, ..
                } if name == f => Some((params, body)),
                _ => None,
            })
        };
        let mut out = Vec::new();
        let mut take = |s: &Stmt, want: &str| {
            if let Stmt::LetDecl {
                name,
                type_ann: Some(a),
                ..
            } = s
                && name == want
            {
                out.push(a.clone());
            }
        };
        let name = |a| self.keys.name(a).to_string();
        match self.keys.data(key) {
            SlotKeyData::Global(n) => {
                let n = name(n);
                let top = self.ast.stmts.iter();
                for s in top.filter(|s| !matches!(s, Stmt::FnDecl { .. })) {
                    crate::ast::walk_stmts(std::slice::from_ref(s), &mut |s| take(s, &n));
                }
            }
            SlotKeyData::Local(f, n) | SlotKeyData::Decl(f, n, _) => {
                let n = name(n);
                if let Some((_, body)) = decl(&name(f)) {
                    crate::ast::walk_stmts(body, &mut |s| take(s, &n));
                }
            }
            SlotKeyData::Param(f, n) => {
                let n = name(n);
                let p = decl(&name(f)).and_then(|(ps, _)| ps.iter().find(|p| p.name == n));
                out.extend(p.and_then(|p| p.type_ann.clone()));
            }
            _ => {}
        }
        out
    }

    /// The element annotations of the array `recv` reads, for an `any`
    /// value appended to it (`ast_throw_info::written_ann`).
    pub(super) fn pushed_elem_anns(&self, recv: ExprId, scope: &super::Scope) -> Vec<String> {
        let anns = match self.ast.get_expr(recv) {
            Expr::Ident(n) => (self.resolve(n, scope)).map_or(Vec::new(), |k| self.binding_anns(k)),
            _ => {
                let binding = |n: &str| self.binding_anns(self.resolve(n, scope)?).pop();
                let class_of = |e| crate::ast_throw_info::class_of(self.expr_types, e);
                let ann = crate::ast_throw_info::written_ann(self.ast, recv, &binding, &class_of);
                ann.into_iter().collect()
            }
        };
        (anns.iter())
            .filter_map(|a| crate::ast_throw_info::elem_ann(self.ast, a))
            .collect()
    }
}
