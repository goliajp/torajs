//! One call of the mapping function of `Array.from(xs, fn)`.

use crate::ssa::{FuncId, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_recv_gate::HofRecv;

/// The mapping function as every step calls it.
pub(super) struct MapFn {
    pub(super) val: Operand,
    pub(super) ty: Type,
    /// The function reads `arguments`, or its typed slots are fed `any`
    /// elements: it takes the boxed variadic dispatch with the full
    /// «kValue, k» pair, never the direct / devirt call.
    pub(super) argv_face: bool,
    /// The index rides after the element.
    pub(super) with_index: bool,
    pub(super) known_fid: Option<FuncId>,
    pub(super) this_arg: Option<HofRecv>,
}

impl MapFn {
    /// `fn(elem [, i])`, led by the thisArg box when there is one.
    pub(super) fn call(&self, ctx: &mut LowerCtx<'_>, elem: ValueId, i: ValueId) -> ValueId {
        // the i64 -> f64 alignment of the index is one direction of the
        // shared argument contract, which the call lanes below apply for
        // every parameter
        let mut call_args: Vec<Operand> = Vec::with_capacity(3);
        if let Some(t) = &self.this_arg {
            call_args.push(t.op);
        }
        call_args.push(Operand::Value(elem));
        // an argv-face function takes the full spec pair: its sig's
        // params are the synthetic argv head, not positional slots
        if self.with_index {
            call_args.push(Operand::Value(i));
        }
        let sig_skip = usize::from(self.this_arg.is_some());
        if self.argv_face {
            return crate::ssa_lower_call_arr_ho_loop::emit_argv_face_call(
                ctx, &self.val, self.ty, call_args, sig_skip, 2,
            );
        }
        // §23.1.2.1 IfAbruptCloseIterator: a throwing mapping function
        // ends the walk (the argv-face conversion checks on its own)
        match self.known_fid {
            Some(fid) => {
                let devirt =
                    ctx.call_fn_value_devirt(fid, self.val, self.ty, call_args, sig_skip, 2);
                let (r, group) = devirt;
                ctx.check_pending(group, None);
                r
            }
            None => {
                let (r, group) = crate::ssa_lower_call_recv_gate::call_hof_cb(
                    ctx,
                    self.val,
                    self.ty,
                    call_args,
                    self.this_arg.as_ref(),
                    2,
                );
                ctx.check_always(group, None);
                r
            }
        }
    }
}
