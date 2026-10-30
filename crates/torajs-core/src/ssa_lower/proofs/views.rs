//! Which receivers are views that may hold a generic instance laid out
//! otherwise (`ssa_lower_pass_0_5::generic_views`), and so read some
//! fields and dispatch their slot calls by name.

use std::collections::HashSet;

use crate::ast::{Expr, ExprId, PropKey};
use crate::ssa::Type;
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_pass_0_5::generic_views::{GenericViews, Laid, class_ref};

/// The layout the instances of the class row `row` are allocated with:
/// what its factory answers, `ret_of` reading a function's return type.
pub(crate) fn row_layout<'a>(
    row: &str,
    fn_table: &std::collections::HashMap<String, crate::ssa::FuncId>,
    ret_of: impl Fn(crate::ssa::FuncId) -> Option<Type>,
    struct_layouts: &'a [Vec<(PropKey, Type)>],
) -> Option<&'a [(PropKey, Type)]> {
    match ret_of(*fn_table.get(&format!("__new_{row}"))?)? {
        Type::Obj(sid) => struct_layouts.get(sid.0 as usize).map(Vec::as_slice),
        _ => None,
    }
}

impl LowerCtx<'_> {
    /// The program's views compared by layout.
    pub(crate) fn laid_views(&self) -> &Laid {
        let views: &GenericViews = self.proofs.views();
        let ret_of = |f| self.signatures.get(&f).copied();
        views.laid(|r| row_layout(r, self.fn_table, ret_of, self.struct_layouts))
    }

    /// The fields a receiver of the checked type `ty` reads by name;
    /// `None` when it is no ambiguous view.
    fn type_view(&self, ty: Option<&crate::check::Type>) -> Option<&HashSet<PropKey>> {
        if self.proofs.views().none() {
            return None;
        }
        self.laid_views().fields.get(class_ref(ty?)?)
    }

    /// Whether a receiver of the checked type `ty` is an ambiguous view.
    pub(crate) fn ambiguous_type(&self, ty: Option<&crate::check::Type>) -> bool {
        self.type_view(ty).is_some()
    }

    /// [`Self::type_view`] of the receiver `recv`. A `this` the body
    /// knows to be laid out as its own type (`ssa_lower_fn::this_guard`)
    /// is no view of anything else.
    fn recv_view(&self, recv: ExprId) -> Option<&HashSet<PropKey>> {
        if self.proofs.views().none() {
            return None;
        }
        let this = match self.ast.get_expr(recv) {
            Expr::This => true,
            Expr::Ident(n) => n == "__this",
            _ => false,
        };
        if this && self.proofs.this_exact {
            return None;
        }
        self.type_view(self.expr_types.get(&recv))
    }

    /// Whether the receiver `recv` is an ambiguous view.
    pub(crate) fn ambiguous_recv(&self, recv: ExprId) -> bool {
        self.recv_view(recv).is_some()
    }

    /// Whether the receiver `recv` reads or writes its field `name` by
    /// name: an instance it may hold lays the field out otherwise.
    pub(crate) fn ambiguous_recv_field(&self, recv: ExprId, name: &str) -> bool {
        self.recv_view(recv)
            .is_some_and(|f| f.iter().any(|k| *k == *name))
    }
}

impl super::Proofs {
    pub(crate) fn views(&self) -> &GenericViews {
        &self.facts.generic_views
    }
}
