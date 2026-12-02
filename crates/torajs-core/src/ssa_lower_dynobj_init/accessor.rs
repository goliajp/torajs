//! Accessor faces on a dynobj-lane object literal: installing one, the
//! reject for a face whose receiver is struct-typed, and the gate that
//! decides whether a literal may take the dynobj lane at all.

use crate::ast::{Expr, ExprId, type_ann::kw};
use crate::ssa::ValueId;
use crate::ssa_lower::LowerCtx;
use torajs_wtf8::Wtf8;

impl<'a> LowerCtx<'a> {
    /// Install one accessor shorthand face as a live AccessorPair entry
    /// on the fresh dynobj. Rides `emit_accessor_define` wholesale (the
    /// dynobj boxes to an Any face for its receiver arm; object-literal
    /// accessors are enumerable + configurable per §13.2.5.5, and the
    /// define kernel's redefine merge folds a get + set on the same
    /// prop into one entry). `lower_accessor_face` answers the
    /// receiver-first BOXED|RECV kind for promoted this-using faces
    /// and generic kinds for this-free ones.
    pub(super) fn emit_dynobj_accessor_field(
        &mut self,
        slot: ValueId,
        prop: &Wtf8,
        face_eid: ExprId,
        is_get: bool,
    ) {
        crate::ssa_lower_accessor::emit_accessor_define_into(
            self,
            slot,
            &crate::ssa_lower_object_define::DefineKey::Name(prop),
            if is_get { Some(face_eid) } else { None },
            if is_get { None } else { Some(face_eid) },
            Some(true),
            Some(true),
            true,
        );
    }

    /// Loud-reject guard for an accessor face that READS a struct-typed
    /// `__this` — a route the AST any-lane predicate can't see (`{...}
    /// as any` non-empty / ObjectLit into a user any param): its struct
    /// offsets off a dynobj receiver read garbage. A receiver-first face
    /// is exempt — `objlit_nominal_settle` owns that admission rule.
    pub(super) fn guard_anylane_recv_face(&self, face_eid: ExprId, what: &str) {
        if let Expr::Closure { fn_name, .. } = self.ast.get_expr(face_eid)
            && let Some(ann) = self.closure_this_ann(fn_name)
            && ann != kw::ANY
            && !self.ast.fnexpr_recv_fns.contains(fn_name)
        {
            panic!(
                "ssa-lower: object-literal {what} with a struct-typed receiver \
                 (`{fn_name}`, this: {ann}) reached the any lane — not yet supported"
            );
        }
    }

    /// An ObjectLit at an any-lane argv slot is safe to promote to the
    /// dynobj lane only when every closure-valued field (method or
    /// accessor face, recursively through nested literals) carries an
    /// any-face `__this` or none: a nominal-this face would hit
    /// `guard_anylane_recv_face`'s reject and turn a working
    /// struct-lane shape into a compile error (`.call({ get name()
    /// {...} })`), and a promoted nominal method reads struct offsets
    /// off a dynobj receiver if invoked. Non-promotable literals keep
    /// the struct route.
    pub(crate) fn objlit_promotable(&self, eid: ExprId) -> bool {
        let Expr::ObjectLit { fields } = self.ast.get_expr(eid) else {
            return false;
        };
        fields
            .iter()
            .all(|(_, feid)| match self.ast.get_expr(*feid) {
                Expr::Closure { fn_name, .. } => {
                    matches!(
                        self.closure_this_ann(fn_name).as_deref(),
                        None | Some(kw::ANY)
                    )
                }
                Expr::ObjectLit { .. } => self.objlit_promotable(*feid),
                _ => true,
            })
    }

    /// The `__this` param ann of a lifted closure's FnDecl — `None`
    /// when the fn has no receiver param (this-free face).
    fn closure_this_ann(&self, fn_name: &str) -> Option<String> {
        for s in &self.ast.stmts {
            if let crate::ast::Stmt::FnDecl { name, params, .. } = s
                && name == fn_name
            {
                return params
                    .iter()
                    .find(|p| p.name == "__this")
                    .map(|p| p.type_ann.clone().unwrap_or_default());
            }
        }
        None
    }
}
