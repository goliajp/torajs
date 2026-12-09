//! Receiver resolution for the array mutators (`pop` / `shift` /
//! `unshift`) — which receiver shapes the typed lanes take and how
//! each one is read. Moved out of `ssa_lower_arr_mutators.rs` at the
//! 500-line limit; the host keeps what a mutation does, this file
//! keeps what it is done to.

use crate::ast::{Expr, ExprId};
use crate::ssa::GlobalTarget;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

impl<'a> LowerCtx<'a> {
    /// Chunk 628 — mutator receiver resolution shared by pop / shift /
    /// unshift. Receiver shapes:
    ///
    /// - Ident bound to a local `Array<T>` — load the stack slot.
    /// - Ident bound to a K.3 const-global `Array<T>` — GlobalRef +
    ///   load.
    /// - Arr-typed Member expr (`b.arr.shift()`) — the field read is
    ///   a +0 borrow and the mutators work in place (pop/shift) or on
    ///   the B1 fixed cell (unshift), so no write-back is needed. The
    ///   checker's expr type gates BEFORE lowering so a decline emits
    ///   nothing.
    /// - Arr-typed Index expr (`z[i].pop()`, chunk 700) — same story:
    ///   the elem read is a +0 borrow and B1 fixed the cell across
    ///   grow, so the historical "no place to store a realloc'd
    ///   pointer" rejection is moot (the chunk-697 push twin).
    /// - A comma or cast over one of the places above (`xs!`, `(0, xs)`).
    /// - An owned temporary, pre-lowered by [`Self::lower_mutator_temp`].
    pub(crate) fn resolve_mutator_arr_receiver(
        &mut self,
        recv_id: ExprId,
    ) -> Option<(Operand, Type)> {
        match self.ast.get_expr(recv_id) {
            Expr::Ident(recv_name) => {
                let recv_name = recv_name.clone();
                self.load_arr_binding(&recv_name)
            }
            Expr::Member { .. } | Expr::Index { .. } => self.lower_arr_place_recv(recv_id),
            // `(0, xs).pop()`, `xs!.pop()` (and the hit branch of
            // `xs?.pop()`, which is spelled that way) read the same cell
            // as the place they wrap. The place must already hold an
            // array: a cast from `any` converts, and mutating the
            // converted value would miss the original. An owned wrapped
            // temp is the pre-lowered arm below.
            Expr::Sequence { .. } | Expr::As { .. }
                if wrapped_place(self.ast, recv_id)
                    .is_some_and(|p| holds_array(self.expr_types.get(&p)))
                    && !self.expr_owned_shape(recv_id) =>
            {
                self.lower_arr_place_recv(recv_id)
            }
            _ => match &self.temps.mutator_recv {
                Some((id, op)) if *id == recv_id => {
                    let op = *op;
                    let ty = self.operand_ty(&op);
                    Some((op, ty))
                }
                _ => None,
            },
        }
    }

    /// A local or const-global `Array<T>` binding, loaded from its slot.
    fn load_arr_binding(&mut self, recv_name: &str) -> Option<(Operand, Type)> {
        if let Some(info) = self.locals.get(recv_name).copied()
            && matches!(info.ty, Type::Arr(_))
        {
            let cur_arr = self.f.append_inst(
                self.cur_block,
                InstKind::Load(info.ty, Operand::Value(info.slot), 0),
                info.ty,
                None,
            );
            return Some((Operand::Value(cur_arr), info.ty));
        }
        if let Some(gty) = self.globals.get(recv_name).copied()
            && matches!(gty, Type::Arr(_))
        {
            let gref = self.f.append_inst(
                self.cur_block,
                InstKind::GlobalRef(GlobalTarget::Data(recv_name.to_string())),
                Type::Ptr,
                None,
            );
            let cur_arr = self.f.append_inst(
                self.cur_block,
                InstKind::Load(gty, Operand::Value(gref), 0),
                gty,
                None,
            );
            return Some((Operand::Value(cur_arr), gty));
        }
        None
    }

    /// A place receiver read by value: the field / element read is a
    /// +0 borrow and the mutators work on the cell in place, so no
    /// write-back is needed. The checker's type gates before lowering
    /// so a decline on it emits nothing.
    fn lower_arr_place_recv(&mut self, recv_id: ExprId) -> Option<(Operand, Type)> {
        if !matches!(
            self.expr_types.get(&recv_id),
            Some(crate::check::Type::Array(_))
        ) {
            return None;
        }
        let v = self.lower_expr(recv_id);
        let ty = self.operand_ty(&v);
        if matches!(ty, Type::Arr(_)) {
            return Some((v, ty));
        }
        // declined after lowering: the next lane consumes this value
        // instead of evaluating the receiver a second time
        self.redispatch_lowered = Some((recv_id, v));
        None
    }

    /// An owned temporary array as the receiver of a mutator —
    /// `[1, 2].pop()`, `mk().shift()`, `[0].unshift(v)`. Legal
    /// programs every engine runs; the resolver above only knew
    /// places (bindings, fields, elements), so these died at lowering
    /// with "unsupported member call shape". B1 fixed the cell across
    /// grow, so the temp needs no write-back: lower it once here,
    /// park it for the throw edges the arm may emit, and let
    /// [`Self::release_mutator_temp`] drop it after the arm.
    ///
    /// Gated to the arms' own admission (`unshift` takes one argument)
    /// so a declined call never sees its receiver evaluated twice.
    pub(crate) fn lower_mutator_temp(
        &mut self,
        callee: ExprId,
        args: &[ExprId],
    ) -> Option<Option<usize>> {
        let Expr::Member { obj, name } = self.ast.get_expr(callee) else {
            return None;
        };
        let admitted =
            matches!(name.as_str(), "pop" | "shift") || (name == "unshift" && args.len() == 1);
        let obj = *obj;
        if !admitted
            || !self.expr_owned_shape(obj)
            || !matches!(
                self.expr_types.get(&obj),
                Some(crate::check::Type::Array(_))
            )
        {
            return None;
        }
        let op = self.lower_expr(obj);
        if !matches!(self.operand_ty(&op), Type::Arr(_)) {
            return None;
        }
        let tok = self.park_owned_temp(obj, &op);
        self.temps.mutator_recv = Some((obj, op));
        Some(tok)
    }

    /// The release half of [`Self::lower_mutator_temp`].
    pub(crate) fn release_mutator_temp(&mut self, tok: Option<usize>) {
        if let Some((obj, op)) = self.temps.mutator_recv.take() {
            self.unpark_owned_temp(tok);
            self.release_owned_temp(obj, &op);
        }
    }
}

/// The place under `recv` when `recv` is a comma or a cast (`(0, xs)`,
/// `xs!`, `xs as T[]`, nested) whose innermost operand is a binding, a
/// field or an element. Its value is then that place's value, read as
/// a borrow.
pub(crate) fn wrapped_place(ast: &crate::ast::Ast, recv: ExprId) -> Option<ExprId> {
    let mut tail = recv;
    while let Expr::Sequence { right: t, .. } | Expr::As { expr: t, .. } = ast.get_expr(tail) {
        tail = *t;
    }
    let place = matches!(
        ast.get_expr(tail),
        Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Member { .. } | Expr::Index { .. }
    );
    (tail != recv && place).then_some(tail)
}

/// An array, or an array that may be absent (`T[] | undefined`).
fn holds_array(ty: Option<&crate::check::Type>) -> bool {
    use crate::check::Type;
    match ty {
        Some(Type::Array(_)) => true,
        Some(Type::Nullable(inner, _)) => matches!(**inner, Type::Array(_)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Ast;

    fn ident(ast: &mut Ast) -> ExprId {
        ast.add_expr(Expr::Ident("xs".into()))
    }

    fn cast(ast: &mut Ast, expr: ExprId, ty: &str) -> ExprId {
        ast.add_expr(Expr::As {
            expr,
            ty_ann: ty.into(),
        })
    }

    #[test]
    fn a_bare_place_is_not_a_wrapper() {
        let mut ast = Ast::default();
        let x = ident(&mut ast);
        assert!(wrapped_place(&ast, x).is_none());
    }

    #[test]
    fn casts_and_commas_over_a_place_are() {
        let mut ast = Ast::default();
        let x = ident(&mut ast);
        let nonnull = cast(&mut ast, x, &crate::ast::type_ann::marker::nonnull());
        assert!(wrapped_place(&ast, nonnull).is_some());
        let typed = cast(&mut ast, nonnull, "number[]");
        assert!(wrapped_place(&ast, typed).is_some());
        let zero = ast.add_expr(Expr::Number(0.0));
        let comma = ast.add_expr(Expr::Sequence {
            left: zero,
            right: typed,
        });
        assert!(wrapped_place(&ast, comma).is_some());
        let o = ast.add_expr(Expr::Ident("o".into()));
        let field = ast.add_expr(Expr::Member {
            obj: o,
            name: "arr".into(),
        });
        let on_field = cast(&mut ast, field, "number[]");
        assert!(wrapped_place(&ast, on_field).is_some());
    }

    #[test]
    fn a_wrapped_non_place_is_not() {
        let mut ast = Ast::default();
        let f = ident(&mut ast);
        let call = ast.add_expr(Expr::Call {
            callee: f,
            args: Vec::new(),
        });
        let wrapped = cast(&mut ast, call, "number[]");
        assert!(wrapped_place(&ast, wrapped).is_none());
        let lit = ast.add_expr(Expr::Array(Vec::new()));
        let wrapped_lit = cast(&mut ast, lit, "number[]");
        assert!(wrapped_place(&ast, wrapped_lit).is_none());
    }
}
