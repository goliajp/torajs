//! Whether an F64-typed expression may be carrying the `undefined`
//! sentinel, and the bit pattern that is it.
//!
//! Split out of [`crate::ssa_lower_nullable_guard`], which is the
//! receiver-guard module its own doc describes; this is the F64 half
//! of the "may this hold a sentinel" family that accreted alongside
//! it. The Str / Substr and pointer halves still live there, as do
//! the two shape helpers both halves consult
//! ([`callee_falls_through`], [`awaited_promise_inner`]).

use crate::ast::{Expr, ExprId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_nullable_guard::{awaited_promise_inner, callee_falls_through};
use torajs_wtf8::Wtf8;

/// RFC 20260708-typed-arr-oob-read chunk 2 — the F64 `undefined`
/// sentinel: a signaling NaN carrying a payload that nothing but a
/// genuine `undefined` wears (the hardware default qNaN is
/// 0x7FF8_0000_0000_0000; the low bits echo VALUE_UNDEFINED=0x0A as
/// a grep anchor).
///
/// "Nothing else wears it" is a fact about the machine, not a hope:
/// every target's FP arithmetic sets the quiet bit of a signaling NaN
/// operand (x86-64 SSE keeps the rest of the payload, AArch64 too
/// unless FPCR.DN), so no arithmetic result has these bits. On
/// AArch64 the program entry also selects FPCR.DN, which makes every
/// NaN result the default one
/// (`torajs-cli::cmd_build_synthesize::FPCR_DN_BIT`). Without either,
/// `a[oob] + 1` would come back bit-for-bit the sentinel and read as
/// `undefined` where the spec says `NaN`.
///
/// [`is_undef_f64_source`] gates the runtime bits compare. Which
/// way it may err is not symmetric, and the mode changed only one
/// side of that: arming where no sentinel can arrive costs one
/// well-predicted compare and is always safe, while *declining* a
/// read that can be holding one answers `NaN` where the program
/// should see `undefined`. So the predicate is allowed to be
/// generous and is not allowed to be clever.
pub(crate) use torajs_abi::F64_UNDEF_SENTINEL_BITS;

/// RFC 20260708-typed-arr-oob-read chunk 2 — true when an
/// F64-typed expression may hold the undefined-NaN sentinel (a
/// `number[]` index read whose OOB exit produced it), or a binding
/// recorded in `ctx.undefable_f64_lets` (let-init of that shape).
/// Over-broad for in-range reads — one predictable bits compare,
/// never wrong.
pub(crate) fn is_undef_f64_source(ctx: &LowerCtx<'_>, eid: ExprId) -> bool {
    match ctx.ast.get_expr(eid) {
        // The `__undef_slot__<T>` marker IS the sentinel, spelled at
        // the source (a generator's completion value, rotation 640).
        Expr::Ident(n) => {
            ctx.undefable_f64_lets.contains(n) || n.starts_with(crate::ast::UNDEF_SLOT_MARKER)
        }
        // `xs?.[i]` takes the same checked-index exit as `xs[i]` — the
        // `?.` only guards the receiver — so it answers the same
        // sentinel. The sibling predicate in
        // `crate::num_width::fallthrough` has always spelled the two
        // together; here only the plain one was listed, so `const a =
        // zs?.[9]` printed NaN and answered `typeof` "number" while
        // `zs[9]` one line above answered `undefined`.
        // A literal key on a struct reads the field it names, as the
        // member arm below does (`o["a-b"]`, `o[0]`).
        Expr::Index { obj, index } | Expr::OptIndex { obj, index } => {
            matches!(
                ctx.expr_types.get(obj),
                Some(crate::check::Type::Array(elem)) if **elem == crate::check::Type::Number
            ) || crate::ast::literal_prop_key(ctx.ast, *index)
                .is_some_and(|k| k.as_str().is_some_and(|n| field_may_hold(ctx, n)))
        }
        // `xs.at(i)` on a number[] rides the same OOB exit as `xs[i]`
        // (RFC 20260721 G1 routes at() through the checked index
        // branch), so its result may hold the sentinel too. RFC
        // 20260722 chunk D — a `find`/`findLast` miss answers the
        // sentinel the same way.
        _ if callee_falls_through(ctx, eid) => true,
        _ if matches!(
            awaited_promise_inner(ctx, eid),
            Some(crate::check::Type::Number)
        ) =>
        {
            true
        }
        Expr::Call { callee, .. } => match ctx.ast.get_expr(*callee) {
            Expr::Member { obj, name }
                if matches!(name.as_str(), "at" | "find" | "findLast" | "pop" | "shift") =>
            {
                matches!(
                    ctx.expr_types.get(obj),
                    Some(crate::check::Type::Array(elem)) if **elem == crate::check::Type::Number
                )
            }
            // a `Map<K, number>` miss (`ssa_lower_map_num_lane`)
            Expr::Member { obj, name } if name == "get" => {
                crate::ssa_lower_map_num_lane::is_lane_receiver(ctx, *obj)
            }
            _ => false,
        },
        // A field read. Unlike the pointer-shaped families a `number`
        // field has no type-level tell — it is seeded with 0 — so the
        // question is whether some write put a sentinel-shaped value
        // in a field of this name (`crate::undef_f64_fields`). Over-
        // broad across two structs sharing a field name, which costs
        // one bits compare; blanket-true for every `number` field
        // would instead arm the ToNumber step on arithmetic that can
        // never see a sentinel.
        //
        // An await whose operand is no promise hands the operand
        // straight back (§27.7.5.3 over PromiseResolve of a
        // non-thenable), bits unchanged, so it answers whatever the
        // operand answers.
        Expr::Member { name, .. } => {
            field_may_hold(ctx, name)
                || crate::num_width::sentinel_member_reads::awaited_plain_operand(
                    ctx.ast,
                    ctx.expr_types,
                    eid,
                )
                .is_some_and(|op| is_undef_f64_source(ctx, op))
        }
        // The value-transparent wrappers — the same set the 11-A1
        // escape visitor names in `collect_value_flow_idents`. What
        // comes out is what went in, so the question passes straight
        // through, and only the cast was being asked. `true ? xs[9] :
        // 0` printed NaN, `typeof` of it answered "number", and
        // `(0, xs[9]) === undefined` answered false — all five shapes
        // silently, because a sentinel that is not recognised is just
        // a NaN.
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => is_undef_f64_source(ctx, *then_branch) || is_undef_f64_source(ctx, *else_branch),
        // Only the right arm: `a ?? b` yields `a` exactly when `a` is
        // neither null nor undefined, and a sentinel-carrying `a` IS
        // undefined, so it can never be what comes out.
        Expr::Nullish { rhs, .. } => is_undef_f64_source(ctx, *rhs),
        Expr::Sequence { right, .. } => is_undef_f64_source(ctx, *right),
        Expr::Assign { value, .. } => is_undef_f64_source(ctx, *value),
        Expr::As { expr, .. } => is_undef_f64_source(ctx, *expr),
        _ => false,
    }
}

/// Whether a read of property `name` may answer the sentinel.
fn field_may_hold(ctx: &LowerCtx<'_>, name: &str) -> bool {
    ctx.undefable_f64_fields.contains(Wtf8::new(name)) || getter_hands_back_sentinel(ctx, name)
}

/// Whether reading property `name` runs a getter whose body can hand
/// the sentinel back.
///
/// An accessor read is still an `Expr::Member`, so it took the field
/// arm above — which asks whether some WRITE filled a field of that
/// name. A getter name is never written, so the answer was always no
/// and `get g() { return this.a }` reported `typeof` "number" for an
/// `undefined` that `typeof c.a` on the same value reported right.
///
/// The fall-through table already knows which functions hand one back
/// (`body_returns_sentinel` reaches the getter's synthesised FnDecl
/// through the same field set), so this is the name -> fn hop that was
/// missing. Over-broad across two classes sharing an accessor name,
/// which costs one bits compare — the same trade the field arm above
/// documents.
fn getter_hands_back_sentinel(ctx: &LowerCtx<'_>, name: &str) -> bool {
    // The three getter tables (instance / static / object-literal)
    // are keyed three different ways; `getter_fn_names` is the one
    // spelling of that union, shared with the width analysis, which
    // asks the same question one phase earlier against the sentinel
    // table it is still closing.
    crate::ast::accessor_lookup::getter_fn_names(ctx.ast, name)
        .iter()
        .any(|fname| ctx.num_f64_slots.returns_undef_on_fallthrough(fname))
}

#[cfg(test)]
mod tests {
    #[test]
    fn f64_undefined_sentinel_mirrors_the_runtime_copy() {
        assert_eq!(
            super::F64_UNDEF_SENTINEL_BITS,
            torajs_rc::F64_UNDEF_SENTINEL_BITS
        );
    }
}
