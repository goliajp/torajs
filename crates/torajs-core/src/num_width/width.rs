//! Expression width classification + slot resolution for the
//! constraint walk in `walk.rs`.

use super::magnitude::{Flow, MAX_COUNTER_STEP};
use super::{Analysis, Scope, SlotKeyId, W, join, literal_is_f64};
use crate::ast::type_ann::kw;
use crate::ast::{BinOp, Expr, ExprId, UnaryOp};

mod binop;
mod call;

impl<'a> Analysis<'a> {
    pub(super) fn add_constraint(&mut self, target: SlotKeyId, (w, m): Flow) {
        self.record_write(target, &w, m);
        match w {
            W::F64 => self.seeds.push(target),
            W::Num(deps) => {
                for (d, growth) in deps {
                    self.edges.entry(d).or_default().push((target, growth));
                }
            }
            W::NotNum => {}
        }
    }

    /// A SMALL integer literal — the Add/Sub increment shape that
    /// keeps a self-feeding counter linear-small (`i = i + 1`
    /// family). Non-constant increments (slot / param / call /
    /// member) can be arbitrarily large per step, so they mark
    /// growth instead.
    ///
    /// The carve-out is a trip-count argument, so it is only sound
    /// while the step is small: a counter stepping by `k` leaves the
    /// exact-i64 window after `2^53 / |k|` trips, and rotation 506
    /// measured the unbounded version of this rule going wrong at
    /// the first big literal (`t += 9007199254740991` printed a
    /// wrapped negative where bun prints `18014398509481982000`).
    /// [`MAX_COUNTER_STEP`] is the largest `|k|` whose trip count to
    /// the window edge stays past the reachability horizon; a bigger
    /// literal marks growth and rides the float_demote guard, which
    /// branch_fold removes again whenever the trip count is
    /// statically bounded.
    fn is_int_const(&self, eid: ExprId, scope: &Scope) -> bool {
        let small = |n: f64| !literal_is_f64(n) && n.abs() <= MAX_COUNTER_STEP as f64;
        match self.ast.get_expr(eid) {
            Expr::Number(n) => small(*n),
            Expr::Unary {
                op: UnaryOp::Neg,
                expr,
            } => {
                matches!(self.ast.get_expr(*expr), Expr::Number(n) if small(*n) && *n != 0.0)
            }
            // A step spelled `const step = 3` is the same counter as
            // one spelled `3` (rotation 507 / 506-06): without this
            // the accumulator was marked growth, kept an f64 slot,
            // and paid a versioned loop plus a per-iteration guard
            // the literal form never sees. `mutable: false` is the
            // guarantee the value cannot change under the read; the
            // slot key is what makes a shadowing local of the same
            // name miss the table rather than borrow its value.
            Expr::Ident(n) => self
                .resolve(n, scope)
                .and_then(|k| self.const_ints.get(&k).copied())
                .is_some_and(small),
            _ => false,
        }
    }

    /// Static width of an expression. F64 seeds mirror the union of
    /// the retired per-site heuristics (fract / out-of-range literal,
    /// Div / Pow, Math.*, NaN / Infinity) plus `-0` literals.
    pub(super) fn width_of(&self, eid: ExprId, scope: &Scope) -> W {
        // A value the checker types `any` reaches a number slot only
        // through ToNumber (§7.1.4), whose result is any Number: no
        // integer face holds it, whatever the value was built from. A
        // body no call enters writes nothing (`idle_bodies`). The
        // bitwise operators are the exception: the checker types them
        // `any` over an `any` operand, yet §13.5.6 / §13.9 / §13.12
        // give them only an int32 / uint32 result (or a BigInt, which a
        // number slot's ToNumber rejects), so `raw.x | 0` stays integer.
        if self.expr_types.get(&eid) == Some(&crate::check::Type::Any)
            && !self.is_idle(eid)
            && !self.is_bitwise(eid)
        {
            return W::F64;
        }
        match self.ast.get_expr(eid) {
            Expr::Number(n) => {
                if literal_is_f64(*n) {
                    W::F64
                } else {
                    W::Num(Vec::new())
                }
            }
            // a program's own binding named `NaN` or `Infinity` is read
            // as the slot it is; only the globals are f64 constants
            Expr::Ident(n) => match self.resolve(n, scope) {
                Some(k) => W::Num(vec![(k, false)]),
                None if n == "NaN" || n == "Infinity" => W::F64,
                None => self.unresolved_read(n, scope),
            },
            // `undefined` in a `number` slot's own spelling (a
            // generator's completion value, an async tail): only an f64
            // slot has the sentinel bits for it, an integer one reads
            // back 0
            Expr::UndefSlot(a) if a == kw::NUMBER => W::F64,
            Expr::UndefSlot(_) => W::NotNum,
            Expr::BinOp { op, left, right } => self.width_of_binop(*op, *left, *right, scope),
            Expr::Unary { op, expr } => match op {
                UnaryOp::Neg => {
                    // `-0` spells Neg(Number(0)) — meaningful f64 sign
                    // state. A non-zero literal negation is the
                    // lower-time ConstI64 fold, and a guard that rules
                    // out a zero operand (`nonzero_neg`) leaves an
                    // exact integer subtract: both keep the operand's
                    // width. W3 S8 — any other `-x` mints -0 when x is
                    // 0, so lowering floats it and the slot mirrors F64.
                    match self.ast.get_expr(*expr) {
                        Expr::Number(n) if *n != 0.0 => self.width_of(*expr, scope),
                        _ if self.nonzero_negs.contains(expr) => self.width_of(*expr, scope),
                        _ => W::F64,
                    }
                }
                // `+x` is ToNumber — strings coerce to fractional
                // values ("3.5" → 3.5), so the result is f64-possible.
                UnaryOp::Plus => W::F64,
                UnaryOp::BitNot => W::Num(Vec::new()),
                UnaryOp::Not => W::NotNum,
            },
            // an optional call answers what the plain call does whenever
            // it answers a number at all
            Expr::Call { callee, args } | Expr::OptCall { callee, args } => {
                self.width_of_call(eid, *callee, args, scope)
            }
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => join(
                self.width_of(*then_branch, scope),
                self.width_of(*else_branch, scope),
            ),
            Expr::Nullish { lhs, rhs } => {
                join(self.width_of(*lhs, scope), self.width_of(*rhs, scope))
            }
            Expr::Sequence { right, .. } => self.width_of(*right, scope),
            Expr::Assign { value, .. } => self.width_of(*value, scope),
            // An assertion is transparent — `x as number` on an i64
            // local keeps the integer face — EXCEPT over an `any`,
            // where lowering materializes the numeric face with a
            // ToNumber whose result is f64 (`ssa_lower_any_cast`'s
            // unbox direction). The gate here is that same predicate,
            // read off the same map, so the two cannot drift.
            //
            // Where the value CAME from says nothing about this: the
            // analysis happily tracks `{v: 3}`'s field as an integer,
            // and reporting that width left containers narrow while
            // the store handed them the f64 the assertion had really
            // produced — `a.push(o.v as number)` and `a[0] = o.v as
            // number` both ended at the loud "width analysis missed
            // this write".
            Expr::As { expr, ty_ann } => {
                if ty_ann == kw::NUMBER
                    && matches!(self.expr_types.get(expr), Some(crate::check::Type::Any))
                {
                    W::F64
                } else if matches!(ty_ann.as_str(), kw::ANY | kw::UNKNOWN | "object") {
                    // The other direction, same reason. A value leaves
                    // the typed world here, and whatever of it reaches a
                    // number slot is materialized by a ToNumber whose
                    // result is an f64 — the width of what went IN says
                    // nothing about it. `let n: number = ("2.5" as any)`
                    // answered 2: the source is a Str, which is not a
                    // number source at all, so the slot kept its default
                    // I64 and truncated the 2.5 the ToNumber produced.
                    // (`as any` over something already Any takes this
                    // arm too, which is where it was already heading.)
                    W::F64
                } else {
                    self.width_of(*expr, scope)
                }
            }
            // `o.x++` answers a value of the width `o.x` holds
            Expr::PostIncr { target, .. } => match self.ast.get_expr(*target) {
                Expr::Ident(n) => match self.resolve(n, scope) {
                    Some(k) => W::Num(vec![(k, false)]),
                    None => W::NotNum,
                },
                Expr::Member { .. } | Expr::Index { .. } => self.width_of(*target, scope),
                _ => W::NotNum,
            },
            // W4 — Member / Index reads depend on the container's
            // elem / field lattice point; the canonical fixpoint
            // resolves them per alias class. Untrackable receivers
            // (string literals etc.) stay NotNum — their props are
            // runtime-typed independent of the width table. `o?.x` /
            // `o?.[i]` read the same slot as `o.x` / `o[i]`.
            Expr::Member { .. }
            | Expr::Index { .. }
            | Expr::OptChain { .. }
            | Expr::OptIndex { .. } => {
                // Ahead of the lattice: an await of what is no promise
                // is its operand; and the two reads that can hand the
                // sentinel back with no key to carry it (an awaited
                // `Promise<number>`, an accessor whose getter falls
                // through — `sentinel_member_reads`) land in F64, as
                // the sentinel is a NaN bit pattern that lowering arms
                // unconditionally; an I64 slot arms nothing, and the
                // `NaN` shown for `undefined` looks exactly like the
                // taint table having missed the value.
                if let Some(w) = self.awaited_width(eid, scope) {
                    return w;
                }
                if self.sentinel_member_reads.contains(&eid) || self.namespace_number_read(eid) {
                    return W::F64;
                }
                match self.container_key_lookup(eid, scope) {
                    Some(k) => W::Num(vec![(k, false)]),
                    None => W::NotNum,
                }
            }
            // Everything else is not a tracked number source.
            _ => W::NotNum,
        }
    }

    /// An operator whose Number result is always an int32 / uint32.
    fn is_bitwise(&self, eid: ExprId) -> bool {
        matches!(
            self.ast.get_expr(eid),
            Expr::BinOp {
                op: BinOp::BitAnd
                    | BinOp::BitOr
                    | BinOp::BitXor
                    | BinOp::Shl
                    | BinOp::Shr
                    | BinOp::UShr,
                ..
            } | Expr::Unary {
                op: UnaryOp::BitNot,
                ..
            }
        )
    }
}
