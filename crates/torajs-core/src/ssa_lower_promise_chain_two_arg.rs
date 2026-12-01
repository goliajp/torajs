//! Two-arg `.then(onOk, onErr)` lowering + the chain callback-repr
//! helper — split out of [`crate::ssa_lower_promise_chain`] (RFC
//! 20260720-anylane-promise-methods knife 3 pushed that file past
//! the 500-line cap; bodies verbatim).

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// One handler operand of a typed chain call, from the argument the
/// program wrote to what the kernel receives.
pub(crate) struct ChainHandler {
    aid: ExprId,
    pre: Operand,
    pub(crate) passed: Operand,
    wrapped: bool,
    parked: Option<usize>,
}

impl LowerCtx<'_> {
    /// 2-arg `.then(onOk, onErr)` — ONE native kernel attach
    /// carrying both handlers (`__torajs_promise_then2`,
    /// rotation 184). The old T-19.l `then(onOk) → mid →
    /// catch(onErr)` chain was value-equivalent but ran a rejected
    /// source's onErr two microtasks late (the rejection forwarded
    /// through `mid` first); §27.2.5.4 attaches both handlers to
    /// the SAME promise in one registration. Each handler word:
    /// low byte = return repr, bit 8 = PARAM_ANY, bit 9 =
    /// THEN2_CLOSURE (env block vs bare fn address).
    pub(crate) fn lower_then_two_arg(
        &mut self,
        src_op: Operand,
        args: &[ExprId],
        on_ok: Operand,
        on_err: Operand,
        unproven: bool,
    ) -> ValueId {
        let on_ok_pre_ty = self.operand_ty(&on_ok);
        let ok_handler = self.prepare_chain_handler(args[0], on_ok, true);
        let on_ok = ok_handler.passed;
        let on_err_pre_ty = self.operand_ty(&on_err);
        let err_handler = self.prepare_chain_handler(args[1], on_err, true);
        let on_err = err_handler.passed;
        let on_ok_ty = self.operand_ty(&on_ok);
        let on_err_ty = self.operand_ty(&on_err);
        let mut ok_word = self.chain_cb_repr_word(args[0], &on_ok_pre_ty)
            | self.chain_cb_param_repr(&on_ok_pre_ty, unproven);
        // the CLOSURE flag alone is about the operand the kernel receives
        if matches!(on_ok_ty, Type::Closure(_)) {
            ok_word |= crate::ssa_lower_promise_repr_mark::THEN2_CLOSURE_FLAG;
        }
        let mut err_word = self.chain_cb_repr_word(args[1], &on_err_pre_ty)
            | self.chain_cb_param_repr(&on_err_pre_ty, true);
        if matches!(on_err_ty, Type::Closure(_)) {
            err_word |= crate::ssa_lower_promise_repr_mark::THEN2_CLOSURE_FLAG;
        }
        let v = self.f.append_inst(
            self.cur_block,
            InstKind::Call(
                self.intrinsics.promise_then2,
                vec![
                    src_op,
                    on_ok,
                    Operand::ConstI64(ok_word),
                    on_err,
                    Operand::ConstI64(err_word),
                ],
            ),
            Type::Promise,
            None,
        );
        // an any-param handler can refuse an UNSTAMPED source at attach;
        // the throw leaves the result null, so a plain check suffices
        if (ok_word | err_word) & crate::ssa_lower_promise_repr_mark::PARAM_ANY_FLAG != 0 {
            self.emit_throw_check(None);
        }
        self.settle_chain_handler(err_handler);
        self.settle_chain_handler(ok_handler);
        v
    }

    /// The kernels take a reference of their own on every handler
    /// (attach inc, dispatch drop), so the call site settles its own:
    /// a fresh closure literal's birth reference, or the bits-ABI wrap
    /// it minted. Without this each `await` leaked the driver's two
    /// handler envs (and through them the async activation). Parked
    /// for the attach's throw edge.
    pub(crate) fn prepare_chain_handler(
        &mut self,
        aid: ExprId,
        pre: Operand,
        may_wrap: bool,
    ) -> ChainHandler {
        let owned = self.throw_temp_of(aid, &pre).is_some();
        let wrap = if may_wrap {
            self.wrap_promise_cb(pre, owned)
        } else {
            None
        };
        let (passed, wrapped, parked) = match wrap {
            Some(w) => {
                let ty = self.operand_ty(&w);
                (w, true, Some(self.push_throw_temp(w, ty)))
            }
            None => (pre, false, self.park_owned_temp(aid, &pre)),
        };
        ChainHandler {
            aid,
            pre,
            passed,
            wrapped,
            parked,
        }
    }

    pub(crate) fn settle_chain_handler(&mut self, h: ChainHandler) {
        self.unpark_owned_temp(h.parked);
        if h.wrapped {
            let ty = self.operand_ty(&h.passed);
            self.emit_drop_value(h.passed, ty);
        } else {
            self.release_owned_temp(h.aid, &h.pre);
        }
    }

    /// knife 3 (RFC 20260720-anylane-promise-methods) — the call
    /// site's static callback-return repr, handed to the then/catch
    /// kernel for its cb-leg result stamp (the forward leg copies
    /// the source's stamp kernel-side). 0 = UNSTAMPED for a return
    /// form the any-lane bridge doesn't decode — stays loud there.
    ///
    /// A handler the checker types as returning `undefined` returns the
    /// null-shaped pointer every `undefined` slot is; it settles
    /// undefined, the value a void return settles.
    pub(crate) fn chain_cb_ret_repr(&self, cb: ExprId, cb_ty: &Type) -> i64 {
        let ret = match cb_ty {
            Type::Closure(sig) | Type::FnSig(sig) => self.fn_sigs[sig.0 as usize].1,
            _ => return 0,
        };
        if ret == Type::Ptr
            && matches!(
                self.expr_types.get(&cb),
                Some(crate::check::Type::Function(_, r)) if **r == crate::check::Type::Undefined
            )
        {
            return crate::ssa_lower_promise_repr_mark::REPR_VOID;
        }
        let as_f64 = matches!(ret, Type::F64);
        crate::ssa_lower_promise_repr_mark::promise_value_repr(&ret, as_f64, false).unwrap_or(0)
    }

    /// RFC 20260720-promise-any-cb knife 1 — the kernels' full repr
    /// word: low byte the cb-return repr (knife 3 above), bit 8 set
    /// when the cb's first parameter is `any` (the kernel boxes the
    /// settled value per the source cell's repr stamp before the
    /// call).
    ///
    /// **Takes the cb type BEFORE `wrap_promise_cb`**, and both
    /// halves need it: the wrap's signature is `(i64) -> i64`, which
    /// names neither end of the handler inside it. Asking the wrapped
    /// operand instead
    ///
    /// - lost the `any` parameter face of a handler wrapped for its
    ///   RETURN alone — `(v: any) => 0` on an f64 value read
    ///   `Promise.resolve(12.5)` back as `9`, exactly one
    ///   `DOUBLE_ENCODE_OFFSET` short, because the kernel skipped the
    ///   boxing an unflagged handler does not ask for;
    /// - reported the cb-leg result as I64 whatever the handler
    ///   actually returned, so a downstream any-lane reader of
    ///   `.then((v: number) => v * 2)` boxed raw f64 bits as an
    ///   integer, and of a string-returning handler boxed the Str
    ///   pointer as one.
    ///
    /// The wrap is transparent to both faces, which is why the
    /// pre-wrap answer is the true one: an `any` parameter is never
    /// the f64 face the adapter converts, so the value reaches the
    /// handler untouched; and the adapter's outbound bitcast leaves
    /// precisely the bits the pre-wrap return face names.
    pub(crate) fn chain_cb_repr_word(&self, cb: ExprId, pre_wrap_ty: &Type) -> i64 {
        let mut w = self.chain_cb_ret_repr(cb, pre_wrap_ty);
        if let Type::Closure(sig) | Type::FnSig(sig) = pre_wrap_ty
            && matches!(self.fn_sigs[sig.0 as usize].0.first(), Some(Type::Any))
        {
            w |= crate::ssa_lower_promise_repr_mark::PARAM_ANY_FLAG;
        }
        w
    }

    /// RFC 20260727 — the lane the kernel must unbox INTO when the
    /// source cell was settled from an `any`. Only the kernel can
    /// decide that (the cell's stamp is the truth, and SSA's
    /// `Type::Promise` is inner-T erased); this hands it the target.
    ///
    /// **Takes the cb type BEFORE `wrap_promise_cb`.** That
    /// wrapper's own signature is `(i64) -> i64` — the f64 bits-ABI
    /// adapter — so asking the wrapped operand what its parameter is
    /// answers I64 for every f64-faced handler, and the kernel would
    /// hand a bit-identical integer to a thunk that bitcasts it: 42
    /// arriving as 2.08e-322.
    ///
    /// A slot whose argument nothing proved (`unproven`: a rejection, or
    /// a fulfillment of a receiver typed `Promise<any>`) is the handler
    /// adapter's to test when [`shaped_slot`] says so.
    pub(crate) fn chain_cb_param_repr(&self, pre_wrap_ty: &Type, unproven: bool) -> i64 {
        let (Type::Closure(sig) | Type::FnSig(sig)) = pre_wrap_ty else {
            return 0;
        };
        let Some(param) = self.fn_sigs[sig.0 as usize].0.first().cloned() else {
            return 0;
        };
        if param == Type::Any {
            return 0;
        }
        if unproven && shaped_slot(param, self.arr_layouts) {
            return crate::ssa_lower_promise_repr_mark::REPR_SHAPED
                << crate::ssa_lower_promise_repr_mark::PARAM_REPR_SHIFT;
        }
        let as_f64 = matches!(param, Type::F64);
        crate::ssa_lower_promise_repr_mark::promise_value_repr(&param, as_f64, false)
            .map(|r| r << crate::ssa_lower_promise_repr_mark::PARAM_REPR_SHIFT)
            .unwrap_or(0)
    }

    /// Whether the value a `.then` / `.catch` handler on the receiver
    /// `src` takes when it fulfills is unproven: the checker types the
    /// receiver `Promise<any>`, which settles with a value of any kind.
    pub(crate) fn settles_unproven(&self, src: ExprId) -> bool {
        use crate::check::Type as T;
        matches!(self.expr_types.get(&src), Some(T::Promise(t)) if **t == T::Any)
    }
}

/// Whether an unproven argument in a handler slot of `ty` is the
/// handler adapter's to test: the adapter tests the slot
/// ([`crate::ssa_lower_boxed_entry::arg_slot_lossy`]), and the kernel
/// cannot itself. A string or number or boolean lane the kernel tests
/// with the adapter's own test, and keeps, since a handler with no
/// adapter still reads such a value in its lane's form; a slot the
/// adapter does not test keeps the lane it had.
fn shaped_slot(ty: Type, arr_layouts: &crate::ssa::ArrLayouts) -> bool {
    !matches!(
        ty,
        Type::I64 | Type::I32 | Type::F64 | Type::Bool | Type::Str
    ) && crate::ssa_lower_boxed_entry::arg_slot_lossy(ty, arr_layouts, false)
}
