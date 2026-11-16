//! W4 / F5 — the width wiring a Promise call site contributes.
//!
//! Split out of `container_methods.rs` under the 500-line discipline.
//! That file answers "what does a member call do to the widths around
//! it" for containers; the Promise statics and the `.then` chain are
//! the one receiver family whose answer is about a value travelling
//! through a settle rather than about elements, and they were the
//! largest block that says so.

use super::{Analysis, Scope, SlotKeyId};
use crate::ast::{Ast, Expr, ExprId, PropKey};
use crate::check::Type;
use std::collections::HashMap;

/// `await p` parses to `p.value`, so this answers the inner type of
/// the promise being awaited (`None` for any other expression).
///
/// A promise's value slot carries whatever settled it, and an async
/// body that runs off its end settles with that width's undefined
/// sentinel (ES §10.2.1.4 step 11) — as does any sentinel-bearing
/// value handed to `Promise.resolve`. Over-broad for the promises
/// that always settle with a real value: one predictable compare,
/// never wrong.
///
/// It lives here, in the module about the Promise value point, rather
/// than beside either caller, because BOTH phases need it and they
/// need it to mean the same thing. Lowering asks in order to arm the
/// read; this analysis asks in order to give the slot the read lands
/// in the width an armed read requires. Those two answers disagreeing
/// is not a small bug — arming a slot that is not wide enough to hold
/// the sentinel is a silent no-op (RFC 20260923 §3.3c), and it looks
/// exactly like the table having missed the value.
pub(crate) fn awaited_promise_inner_of<'t>(
    ast: &Ast,
    expr_types: &'t HashMap<ExprId, crate::check::Type>,
    eid: ExprId,
) -> Option<&'t crate::check::Type> {
    let Expr::Member { obj, name } = ast.get_expr(eid) else {
        return None;
    };
    if name != "value" {
        return None;
    }
    match expr_types.get(obj) {
        Some(crate::check::Type::Promise(inner)) => Some(inner),
        // a nullable promise whose inner keeps its own lane under the
        // nullish spelling; one on the any lane reads no value point
        Some(t) => crate::check::awaited::sole_promise_inner(t)
            .filter(|i| !crate::check::awaited::nullable_rides_any(i)),
        None => None,
    }
}

impl Analysis<'_> {
    /// The width of the await `eid` (a read the parser marked, or the
    /// `this.__sent` an async body's await became) when its operand is
    /// no typed promise: an operand that is no promise is the answer
    /// itself (§27.7.5.3 over PromiseResolve of a non-thenable), at its
    /// own width; an `any` one, or one that may or may not be a
    /// promise, settles with whatever it holds, which a number slot
    /// takes as an f64.
    pub(super) fn awaited_width(&self, eid: ExprId, scope: &Scope) -> Option<super::W> {
        let origin = match self.ast.get_expr(eid) {
            _ if self.ast.yield_into_await_origins.contains_key(&eid) => {
                self.ast.yield_into_await_origins[&eid]
            }
            Expr::Member { obj, .. } if self.ast.await_value_reads.contains(&eid) => *obj,
            _ => return None,
        };
        match self.expr_types.get(&origin)? {
            Type::Promise(_) => None,
            t if super::sentinel_member_reads::awaits_itself(t) => {
                Some(self.width_of(origin, scope))
            }
            // a promise or not: the operand's own width says nothing
            // of what it settles with
            _ => Some(super::W::F64),
        }
    }

    /// ②.6b — value-point wiring for the Promise statics. The
    /// single-value statics (`resolve` / `reject`) feed the argument's
    /// width into the result's `value` point; thenable absorption
    /// passes the inner promise's point through. The combinators
    /// (`all` / `race` / `any`) fan the source elements' `value`
    /// points into the result's: `all` resolves to an ARRAY of those
    /// values (Elem of the result point), `race` / `any` to ONE of
    /// them (the result point itself). `allSettled` resolves to an
    /// array of `{status, value}` records whose `value` field holds
    /// what each source settled with, so that field joins the source
    /// points (the rejected `{status, reason}` twin shares its layout).
    /// Fired from member_call_effects (every call site), keyed by the
    /// call's Anon origin.
    pub(super) fn promise_static_wiring(
        &mut self,
        eid: ExprId,
        name: &str,
        args: &[ExprId],
        scope: &Scope,
    ) {
        let anon = self.keys.anon(eid.0);
        self.mark_containerish(anon);
        let pv = self.keys.field(anon, "value");
        if matches!(name, "resolve" | "reject")
            && let Some(a0) = args.first()
        {
            let w = self.flow(*a0, scope);
            self.add_container_constraint(pv, w);
            // a rejection's reason shares the slot (a number reason is
            // read at the point's width), but no reader of the value
            // reads it as the value's container: joining it there
            // left a `Promise<number>` point in the class of an
            // `Error`, which keeps its form
            if let Some(ak) = self.container_key_of(*a0, scope)
                && name == "resolve"
            {
                // RFC 20260726-array-elem-width — which point the
                // argument contributes depends on what it IS. Handing
                // `resolve` another promise passes that promise's value
                // through, so the two value points join. Handing it a
                // plain container makes that container the value, so
                // the argument's OWN point is what joins.
                //
                // Only the first reading existed, so an array literal
                // in `Promise.resolve([1, 2, 3])` sat in a different
                // class from the binding that awaited it: the binding
                // widened on a fractional write and read the untouched
                // i64 literal back as 1e-323, silently.
                // a nullable promise passes its live promise's value
                // through the same way
                if self.expr_types.get(a0).is_some_and(|t| {
                    matches!(t, crate::check::Type::Promise(_))
                        || crate::check::awaited::promise_or_nullish(t)
                }) {
                    self.uf.union(&self.keys, pv, self.keys.field(ak, "value"));
                    // the point then holds what that promise settles
                    // with: when that is a container, the evidence
                    // belongs on this point too, or the guarded copy
                    // edge of a typed binding that awaits it never
                    // activates and reads the settled object's fields
                    // at the width of a class no write ever touched
                    if self.settles_to_container(*a0) {
                        self.mark_containerish(pv);
                    }
                } else {
                    // the point holds a container: evidence on the point
                    // itself, so the copy edge of a binding that awaits
                    // it under another spelling (`const s = await o.m()`
                    // reads the method's own key) activates, as for
                    // `all` below
                    self.mark_containerish(pv);
                    self.uf.union(&self.keys, pv, ak);
                }
            }
        }
        if matches!(name, "all" | "race" | "any" | "allSettled")
            && let Some(a0) = args.first()
            && let Some(ak) = self.container_key_of(*a0, scope)
        {
            let src_elem_pv = self.keys.field(self.keys.elem(ak), "value");
            self.combinator_wiring(name, pv, src_elem_pv);
            if self.elems_settle_to_container(*a0) {
                // the point that holds one source's settled container,
                // as `resolve` marks it above
                let held = match name {
                    "all" => self.keys.elem(pv),
                    "allSettled" => self.keys.field(self.keys.elem(pv), "value"),
                    _ => pv,
                };
                self.mark_containerish(held);
            }
            if matches!(name, "all" | "allSettled") {
                self.array_combinators.push((ak, pv));
            }
        }
    }

    /// Does the promise `eid` (or nullable promise) settle with an
    /// object, a class instance or an array: a container whose value
    /// point needs evidence of its own. A scalar inner is left out,
    /// since a guarded edge must not glue scalar classes together.
    fn settles_to_container(&self, eid: ExprId) -> bool {
        self.expr_types
            .get(&eid)
            .is_some_and(|t| holds_container(&crate::check::awaited::settled_type(t.clone())))
    }

    /// [`Self::settles_to_container`] for the elements of the array a
    /// combinator reads its source promises from.
    fn elems_settle_to_container(&self, eid: ExprId) -> bool {
        match self.expr_types.get(&eid).map(Type::non_nullish) {
            Some(Type::Array(elem)) => {
                holds_container(&crate::check::awaited::settled_type((**elem).clone()))
            }
            _ => false,
        }
    }

    /// A combinator call's result value point `pv` against the source
    /// elements' value point.
    fn combinator_wiring(&mut self, name: &str, pv: SlotKeyId, src_elem_pv: SlotKeyId) {
        if name == "allSettled" {
            self.mark_containerish(pv);
            let rec = self.keys.elem(pv);
            self.mark_containerish(rec);
            self.uf
                .union(&self.keys, self.keys.field(rec, "value"), src_elem_pv);
        } else if name == "all" {
            // The result's value is a fresh array the runtime fills
            // from each source promise's raw value slot — container
            // evidence on the point itself, so the
            // `let r = await Promise.all(...)` guarded copy edge
            // activates.
            self.mark_containerish(pv);
            self.uf.union(&self.keys, self.keys.elem(pv), src_elem_pv);
        } else {
            self.uf.union(&self.keys, pv, src_elem_pv);
        }
    }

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
    pub(super) fn promise_chain_wiring(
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

    /// The class getters among the function `fname` of the declared
    /// return type `r`, when that is a promise: see
    /// [`Self::promise_getter_union`].
    pub(super) fn promise_getter_unions(&mut self, fname: &str, r: &str) {
        if !r.starts_with("Promise<") {
            return;
        }
        let ast = self.ast;
        let mut rows: Vec<_> = ast.accessor_getters.iter().collect();
        rows.retain(|(_, f)| *f == fname);
        rows.sort();
        for ((class, prop), _) in rows {
            let ret = self.keys.ret(fname);
            self.promise_getter_union(self.keys.class(class), prop.clone(), ret);
        }
    }

    /// The field `fname` of the object literal `lit`, stored at `fk`
    /// with the value `fe`, when it is a getter (`__getter_<prop>`)
    /// returning a promise: see [`Self::promise_getter_union`].
    pub(super) fn objlit_promise_getter(
        &mut self,
        lit: SlotKeyId,
        fname: &PropKey,
        fk: SlotKeyId,
        fe: ExprId,
    ) {
        if let Some(prop) = fname.lossy().strip_prefix("__getter_")
            && let Some(Type::Function(_, r)) = self.expr_types.get(&fe)
            && matches!(**r, Type::Promise(_))
        {
            let ret = self.keys.field(fk, "__ret");
            self.promise_getter_union(lit, prop.into(), ret);
        }
    }

    /// A getter answers the reads of its property, so a promise it
    /// returns settles the value point those reads await: `ret` (the
    /// getter's result) joins the property `prop` of `holder` (its
    /// class, or the object literal that holds it).
    pub(super) fn promise_getter_union(
        &mut self,
        holder: SlotKeyId,
        prop: PropKey,
        ret: SlotKeyId,
    ) {
        let fk = self.keys.field(holder, &prop);
        self.mark_containerish(holder);
        self.mark_containerish(fk);
        self.mark_containerish(ret);
        self.uf.union(&self.keys, fk, ret);
    }

    /// Width edges `a → b` and `b → a`, neither marked growth: a value
    /// handed across unchanged cannot close a growth cycle.
    fn both_ways(&mut self, a: SlotKeyId, b: SlotKeyId) {
        self.c_edges.entry(a).or_default().push((b, false));
        self.c_edges.entry(b).or_default().push((a, false));
    }
}

/// Is `t`, nullish members aside, an object, a class instance or an
/// array?
fn holds_container(t: &Type) -> bool {
    matches!(
        t.non_nullish(),
        Type::Struct(_) | Type::ClassRef(_) | Type::Array(_)
    )
}
