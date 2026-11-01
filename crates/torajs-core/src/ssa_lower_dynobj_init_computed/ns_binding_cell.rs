//! Which namespace object fields lower as a cell over their export's
//! global slot (`try_emit_ns_binding_field`) instead of a copy.

use crate::ast::{Expr, ExprId};
use crate::ssa_lower::LowerCtx;

impl LowerCtx<'_> {
    /// The export a namespace field is a cell over, with the cell's
    /// representation: a mutable or not yet initialized export the
    /// global lane homed.
    pub(super) fn ns_binding_cell(&self, fval_eid: ExprId) -> Option<(String, i64)> {
        let cell = self.homed_ns_binding(fval_eid);
        // the copy reads the binding where the literal is built; a
        // top-level literal's field over one initialized at its import
        // has that read left unguarded, so only a cell answers its dead
        // zone
        debug_assert!(
            cell.is_some()
                || !crate::ast::ns_tdz_flag::deferred_cell_fields(self.ast, &self.ast.stmts)
                    .contains(&fval_eid),
            "ssa-lower: a namespace field over a binding initialized at its import \
             fell back to a copy"
        );
        cell
    }

    fn homed_ns_binding(&self, fval_eid: ExprId) -> Option<(String, i64)> {
        if !self.ast.ns_binding_fields.contains(&fval_eid) {
            return None;
        }
        let Expr::Ident(local) = self.ast.get_expr(fval_eid) else {
            return None;
        };
        let slot_ty = self.globals.get(local)?;
        let kind = crate::ssa_lower_stmt_let_decl_global::global_cell_kind(slot_ty)?;
        crate::ast_refs::ns_live_exports(self.ast)
            .contains(local)
            .then(|| (local.clone(), kind))
    }
}
