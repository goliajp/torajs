//! One member of a dynobj-lane object literal, dispatched by its shape:
//! computed key, `__proto__`, accessor face, spread, namespace binding,
//! `undefined`, nested literal, or a plain value.

use crate::ast::{Expr, ExprId, PropKey};
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_dynobj_init_computed::SetLane;
use torajs_wtf8::Wtf8Buf;

impl<'a> LowerCtx<'a> {
    /// Set one `(name, value)` member into the dynobj behind `slot`.
    pub(super) fn lower_dynobj_member(
        &mut self,
        slot: ValueId,
        fname: PropKey,
        fval_eid: ExprId,
        fresh: SetLane,
    ) {
        // a computed-key field evaluates its key at runtime (field
        // order = spec evaluation order) and stores under the
        // ToString'd name
        if let Some(&key_eid) = self.ast.objlit_computed_keys.get(&fval_eid) {
            self.lower_dynobj_computed_member(slot, key_eid, fval_eid, fresh);
            return;
        }
        // §13.2.5.5 — the literal `__proto__: v` member sets
        // [[Prototype]], never an own entry: a cell lands in the
        // simulation slot, null marks the null-proto bit, any other
        // value is silently ignored — exactly the Annex B setter core's
        // contract (the fresh literal cannot be non-extensible or form
        // a cycle, so its refusal path is unreachable). The value box is
        // a borrow (the core takes its own stake).
        if fname == "__proto__" && !self.ast.objlit_shorthand_proto_exprs.contains(&fval_eid) {
            self.emit_dynobj_proto_field(slot, fval_eid);
            return;
        }
        // accessor shorthand members (`{ get baz() {} }` parses to a
        // `__getter_baz` field) install a real AccessorPair entry, not a
        // data field (which would read back undefined and answer no
        // descriptor). A this-using face was promoted to the
        // `__this: any` receiver-first shape by `objlit_nominal`; one
        // still carrying a nominal `__this` is rejected loudly.
        if let Some(prop) = fname.strip_prefix("__getter_").map(Wtf8Buf::from) {
            self.guard_anylane_recv_face(fval_eid, "accessor getter");
            self.emit_dynobj_accessor_field(slot, &prop, fval_eid, true);
            return;
        }
        if let Some(prop) = fname.strip_prefix("__setter_").map(Wtf8Buf::from) {
            self.guard_anylane_recv_face(fval_eid, "accessor setter");
            self.emit_dynobj_accessor_field(slot, &prop, fval_eid, false);
            return;
        }
        // `{ ...src }` must run before the `undefined` arm below:
        // `{ ...undefined }`'s value expr is `Ident("undefined")` (a
        // nullish source contributes nothing inside the kernel)
        if let Some(omit) = crate::check_type_of_object_lit::spread_omit_set(&fname) {
            self.emit_dynobj_spread_member(slot, fval_eid, omit);
            return;
        }
        self.lower_dynobj_plain_member(slot, fname, fval_eid, fresh);
    }

    /// A computed ACCESSOR face routes through the accessor define
    /// kernel with the runtime key (`DefineKey::Expr` — §7.1.19 Symbol
    /// pass-through included); a computed data field keeps the
    /// key-parameterized store.
    fn lower_dynobj_computed_member(
        &mut self,
        slot: ValueId,
        key_eid: ExprId,
        fval_eid: ExprId,
        fresh: SetLane,
    ) {
        if let Some(&is_get) = self.ast.objlit_computed_accessors.get(&fval_eid) {
            let what = if is_get {
                "accessor getter"
            } else {
                "accessor setter"
            };
            self.guard_anylane_recv_face(fval_eid, what);
            crate::ssa_lower_accessor::emit_accessor_define_into(
                self,
                slot,
                &crate::ssa_lower_object_define::DefineKey::Expr(key_eid),
                if is_get { Some(fval_eid) } else { None },
                if is_get { None } else { Some(fval_eid) },
                Some(true),
                Some(true),
                true,
            );
            return;
        }
        self.emit_dynobj_computed_field(slot, key_eid, fval_eid, fresh);
    }

    /// `{ ...src }` runs the §7.3.25 runtime CopyDataProperties walk
    /// into the fresh dynobj (pointer-slot form: a member_set resize
    /// writes the relocated block back through `slot`).
    fn emit_dynobj_spread_member(&mut self, slot: ValueId, fval_eid: ExprId, omit: Vec<&str>) {
        let src = self.lower_expr(fval_eid);
        let src_ty = self.operand_ty(&src);
        let src_any = if matches!(src_ty, Type::Any) {
            src
        } else {
            self.box_to_any_from_expr(fval_eid, src)
        };
        // §7.3.25 excludedItems ride to the kernel as one Str cell of
        // comma-separated names, the spelling the sentinel carries them
        // in. The walk skips them BEFORE [[Get]]: copying and then
        // deleting answers with the right properties but runs the
        // excluded getters, a side effect the program can see.
        let excluded = if omit.is_empty() {
            Operand::ConstPtrNull
        } else {
            Operand::Value(self.intern_string_literal(&omit.join(",")))
        };
        self.f.append_void(
            self.cur_block,
            InstKind::Call(
                self.intrinsics.dynobj_spread_from,
                vec![Operand::Value(slot), src_any, excluded],
            ),
        );
        self.release_owned_temp(fval_eid, &src);
        self.emit_throw_check(None);
    }

    /// A data member that is not a spread, an accessor or `__proto__`.
    fn lower_dynobj_plain_member(
        &mut self,
        slot: ValueId,
        fname: PropKey,
        fval_eid: ExprId,
        fresh: SetLane,
    ) {
        // A namespace field over a mutable export is a cell over the
        // export's global slot, not a copy of its value.
        if self.try_emit_ns_binding_field(slot, &fname, fval_eid) {
            return;
        }
        // An `undefined` field stores the ANY_UNDEF slot pair — the
        // general lower answers the same ConstPtrNull shape as `null`,
        // which would collapse the two (`{u: undefined}` reading back
        // `=== null`). A local binding shadowing `undefined` keeps the
        // general path.
        if matches!(self.ast.get_expr(fval_eid), Expr::Ident(n) if n == "undefined")
            && !self.locals.contains_key("undefined")
        {
            self.emit_dynobj_set(
                slot,
                &fname,
                Operand::ConstI64(5),
                Operand::ConstI64(0),
                fresh,
            );
            return;
        }
        // A nested ObjectLit recurses through the dynobj lane, so the
        // whole literal tree lives in the any world and runtime
        // descriptor walks and reflection see dynobj-backed inner
        // objects. The fresh dynobj's +1 transfers into the bucket (no
        // inc, no drop). `as` casts are value-layer pass-throughs —
        // strip them so `{ p: {} as any }` recurses the same as
        // `{ p: {} }`.
        let mut lit_eid = fval_eid;
        while let Expr::As { expr, .. } = self.ast.get_expr(lit_eid) {
            lit_eid = *expr;
        }
        if fname != "__spread__" && matches!(self.ast.get_expr(lit_eid), Expr::ObjectLit { .. }) {
            let nested = self.lower_dynobj_init(lit_eid);
            self.emit_dynobj_set(slot, &fname, Operand::ConstI64(4), nested, fresh);
            return;
        }
        self.emit_dynobj_field_value(slot, &fname, fval_eid, None, fresh);
    }
}
