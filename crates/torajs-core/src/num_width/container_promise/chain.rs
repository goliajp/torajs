//! The width wiring of a promise chain call (`then` / `catch` /
//! `finally`): which points of the source promise, its handlers and
//! the derived promise share a class or a width edge.

use super::super::{Analysis, Scope, SlotKeyId};
use crate::ast::ExprId;
use crate::check::Type;

impl Analysis<'_> {
    /// ②.6b — value-point wiring for a promise chain call. The value
    /// slot is raw 8 bytes the runtime moves blindly (settled-state
    /// passthrough, cb invocation, resolve(result, cb_ret)), so every
    /// party touching one slot unions into one ABI class: source and
    /// result `value` points plus each handler's user param / ret.
    ///
    /// Each cb face unions ONLY when its annotation is number-domain
    /// (`: number` or unannotated) — promise slots carry any type,
    /// and gluing a `(s: string) => number` param into the numeric
    /// class poisons it (a T→U chain even closes a growth cycle
    /// through the passthrough union: Ret(tagN) ≡ Param(tagN) seeded
    /// the whole chain F64 — the async-025 regression). The width
    /// table only ever answers number-faced queries, so non-number
    /// faces simply stay out.
    pub(in crate::num_width) fn promise_chain_wiring(
        &mut self,
        eid: ExprId,
        recv: SlotKeyId,
        name: &str,
        args: &[ExprId],
        scope: &Scope,
    ) {
        let anon = self.keys.anon(eid.0);
        self.mark_containerish(anon);
        let src_pv = self.keys.field(recv, "value");
        let res_pv = self.keys.field(anon, "value");
        self.uf.union(&self.keys, res_pv, src_pv);
        if name != "finally" {
            // `.then(onOk, onErr)` — both handlers read the same
            // source slot and resolve the same result.
            for a in args.iter().take(2) {
                if let Some(cb) = self.callee_fn_name(*a) {
                    let (p_num, r_num) = self.fn_number_faces(&cb);
                    if p_num && let Some(p0) = self.callback_params(&cb).first() {
                        self.uf.union(&self.keys, src_pv, self.keys.param(&cb, p0));
                        if let Some(Type::Function(ps, _)) = self.expr_types.get(a)
                            && ps.first() == Some(&Type::Number)
                        {
                            self.promise_reads
                                .faces
                                .insert(self.keys.field(recv, "value"));
                        }
                    }
                    if r_num {
                        self.uf.union(&self.keys, res_pv, self.keys.ret(&cb));
                    }
                } else if let Some(pk) = self.callback_projection(*a, "__p0", scope) {
                    // a handler read out of a slot: only the any lane
                    // converts the value through its boxed entry; a
                    // typed lane hands raw bits through a bitcast
                    // thunk and an inline await reads the slot raw, so
                    // each face widens with its value point both ways.
                    // Edges rather than a union: the slot's projection
                    // class may hold handlers whose faces are not
                    // numbers, which must not join the value class.
                    self.both_ways(src_pv, pk);
                    if let Some(rk) = self.callback_projection(*a, "__ret", scope) {
                        self.both_ways(res_pv, rk);
                    }
                }
            }
        }
    }
}
