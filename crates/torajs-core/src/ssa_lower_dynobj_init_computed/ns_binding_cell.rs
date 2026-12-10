//! Which namespace object fields lower as a cell over their export's
//! global slot (`try_emit_ns_binding_field`) instead of a copy.

use crate::ssa::GlobalTarget;
use torajs_abi::dynobj::KIND_FLAG_UNDEF_UNTIL_INIT;
use torajs_wtf8::Wtf8;

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;

impl LowerCtx<'_> {
    /// The export a namespace field is a cell over, with the cell's
    /// representation: a mutable or not yet initialized export the
    /// global lane homed.
    pub(super) fn ns_binding_cell(&self, fval_eid: ExprId) -> Option<(String, i64)> {
        let cell = self.homed_ns_binding(fval_eid);
        // the copy reads the binding where the literal is built; a
        // literal's field over one initialized at its import has that
        // read left unguarded, so only a cell answers its dead zone
        debug_assert!(
            cell.is_some()
                || !crate::ast::ns_tdz_flag::deferred_cell_fields(self.ast).contains(&fval_eid),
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

impl LowerCtx<'_> {
    /// A namespace object's field over a MUTABLE export (§10.4.6.8 —
    /// the object reads the binding on each access, never a copy):
    /// the entry is defined as a cell over the export's global slot,
    /// with the slot's address and representation. Answers false
    /// for every other field, and for an export the global lane did
    /// not home (a closure captures it), which keeps the value copy.
    pub(crate) fn try_emit_ns_binding_field(
        &mut self,
        slot: ValueId,
        fname: &Wtf8,
        fval_eid: ExprId,
    ) -> bool {
        let Some((local, kind)) = self.ns_binding_cell(fval_eid) else {
            return false;
        };
        let key = self.intern_string_literal(fname);
        let ptr = self.f.append_inst(
            self.cur_block,
            InstKind::GlobalRef(GlobalTarget::Data(self.globals.id(&local))),
            Type::Ptr,
            None,
        );
        // the binding's initialization flag, when `flag_ns_tdz` gave
        // it one (declared after the namespace literal): the cell
        // answers the dead zone off it; a `var`'s flag answers undefined
        // instead; null = initialized by now
        let tdz = format!("{}{local}", crate::ast::NS_INIT_FLAG_PREFIX);
        let var = crate::ast::ns_tdz_flag::ns_var_flag(self.ast, &local);
        let (flag, kind) = if self.globals.contains_key(&var) {
            (var, kind | KIND_FLAG_UNDEF_UNTIL_INIT as i64)
        } else {
            (tdz, kind)
        };
        let init = if self.globals.contains_key(&flag) {
            Operand::Value(self.f.append_inst(
                self.cur_block,
                InstKind::GlobalRef(GlobalTarget::Data(self.globals.id(&flag))),
                Type::Ptr,
                None,
            ))
        } else {
            Operand::ConstPtrNull
        };
        self.f.append_void(
            self.cur_block,
            InstKind::call(
                self.intrinsics.dynobj_define_binding,
                vec![
                    Operand::Value(slot),
                    Operand::Value(key),
                    Operand::Value(ptr),
                    Operand::ConstI64(kind),
                    init,
                ],
            ),
        );
        true
    }
}
