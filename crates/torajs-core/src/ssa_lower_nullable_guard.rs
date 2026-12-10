//! RC-4 F1a — nullable-arr receiver guard emission.
//!
//! `re.exec(s)` / `s.match(re)` answer null on miss (checker types
//! them `Nullable<Array<Str>>`); the un-narrowed decay consumption
//! (`m.length`, `m[i]`) reaches the inline Load paths, so a miss
//! SIGSEGVd. The two consumption arms call
//! [`emit_nullable_arr_guard`] in front of their load: when the
//! receiver is a nullable-arr source, it emits
//! `__torajs_arr_null_check(arr)` (arms a catchable TypeError on
//! NULL — torajs-arr/null_guard.rs) + `check_kernel()`.
//!
//! Receiver shapes recognized as nullable-arr sources:
//! - an Ident recorded in `ctx.nullable_arr_lets` (let-init
//!   exec/match shape, filled by the LetDecl arm in declaration
//!   order — a shadowing same-named non-exec binding also guards:
//!   over-broad is one predictable cmp, never wrong, since NULL in
//!   a plain arr slot is the same TypeError);
//! - a direct `<recv>.exec(...)` / `<recv>.match(...)` call chain
//!   (`re.exec(s).length`).
//!
//! V3-18 narrowed reads (`if (m !== null) { m[0] }`) still guard —
//! the lowering has no narrow context; one well-predicted non-null
//! cmp on a cold-ish path (exec-result consumption is not an
//! inner-loop bench shape).

use crate::ast::{Expr, ExprId};
use crate::modules::load_builtin::is_process;

use crate::ssa_lower::LowerCtx;
pub(crate) use cell_types::spells_undef_with_generic_cell;
pub(crate) use passed_through::passed_through;

mod call_cell;
mod cell_types;
mod passed_through;
mod undef_cell;
pub(crate) use crate::ssa_lower_nullable_guard_emit::{
    emit_entry_guards, emit_nullable_arr_guard, emit_nullable_str_guard, emit_slot_guard,
    emit_undef_cell_guard, emit_undefable_heap_guard,
};
pub(crate) use undef_cell::{
    box_keyed_recv, holds_cell_unproven_only, holds_undef_cell, to_object_arg, undefable_read_ty,
};

/// True when `obj`'s value may legally be null per the checker's
/// Nullable<Array> typing (exec/match result).
pub(crate) fn is_nullable_arr_source(ctx: &LowerCtx<'_>, obj: ExprId) -> bool {
    match ctx.ast.get_expr(obj) {
        Expr::Ident(n) => ctx.nullable_arr_lets.contains(n),
        Expr::Call { callee, .. } => {
            if let Expr::Member { name, .. } = ctx.ast.get_expr(*callee) {
                matches!(name.as_str(), "exec" | "match")
            } else {
                false
            }
        }
        _ => false,
    }
}

/// RFC 20260725-fallthrough-return knives 1-2 — true when `eid` calls
/// a function whose body can run off its end, which answers
/// `undefined` there (ES §10.2.1.4 step 11) and so hands back that
/// return width's sentinel. Every "may this hold the sentinel"
/// predicate below consults it: the answer is a property of the
/// callee, not of the width it arrives in.
pub(crate) fn callee_falls_through(ctx: &LowerCtx<'_>, eid: ExprId) -> bool {
    let Expr::Call { callee, .. } = ctx.ast.get_expr(eid) else {
        return false;
    };
    matches!(
        ctx.ast.get_expr(*callee),
        Expr::Ident(f) if ctx.num_f64_slots.returns_undef_on_fallthrough(f)
    )
}

/// `await p` parses to `p.value` — the lowering-side spelling of
/// [`crate::num_width::awaited_promise_inner_of`], which is where the
/// shape lives because the width analysis has to agree with it
/// exactly. Every "may this hold the sentinel" predicate consults it
/// for its own width.
pub(crate) fn awaited_promise_inner<'c>(
    ctx: &'c LowerCtx<'_>,
    eid: ExprId,
) -> Option<&'c crate::check::Type> {
    crate::num_width::awaited_promise_inner_of(ctx.ast, ctx.expr_types, eid)
}

/// An `any` value asserted `string`: the cast keeps `null` as the Str
/// slot's NULL and `undefined` as its sentinel instead of converting
/// them, so whatever slot takes the answer can hold either.
pub(crate) fn is_any_as_string(ctx: &LowerCtx<'_>, eid: ExprId) -> bool {
    matches!(ctx.ast.get_expr(eid), Expr::As { expr, ty_ann }
        if ty_ann == crate::ast::type_ann::kw::STRING
            && matches!(ctx.expr_types.get(expr), Some(crate::check::Type::Any)))
}

/// The field a literal-keyed read on a struct or class instance names
/// (`o[0]` reads the field `"0"`, as the index-read lowering does).
pub(crate) fn literal_field_read(
    ctx: &LowerCtx<'_>,
    obj: ExprId,
    index: ExprId,
) -> Option<crate::ast::PropKey> {
    if !matches!(
        ctx.expr_types.get(&obj),
        Some(crate::check::Type::Struct(_) | crate::check::Type::ClassRef(_))
    ) {
        return None;
    }
    crate::ast::literal_prop_key(ctx.ast, index)
}

/// RFC 20260707-undefined-sentinel-repr chunk 1 — true when a
/// Str-typed expression may legally hold NULL (missed exec/match
/// capture slot per the 591 NULL-means-undefined convention):
/// an element load off a nullable-arr source (`m[1]`), or a
/// binding recorded in `ctx.nullable_str_lets` (let-init of that
/// shape, alias-propagated). Also a string read the census did not
/// prove live, as for the heap sources below.
pub(crate) fn is_nullable_str_source(ctx: &LowerCtx<'_>, eid: ExprId) -> bool {
    is_nullable_str_shape(ctx, eid)
        || (matches!(ctx.expr_types.get(&eid), Some(crate::check::Type::String))
            && ctx.proofs.unproven_read(eid))
        || (passed_through(ctx.ast, eid).into_iter().flatten())
            .any(|e| is_nullable_str_source(ctx, e))
}

/// [`is_nullable_str_source`] without the census: the shapes whose
/// nullish value the static type does not carry. A `+` asks this one,
/// since its concatenation spells NULL as `null` itself.
pub(crate) fn is_nullable_str_shape(ctx: &LowerCtx<'_>, eid: ExprId) -> bool {
    // A read the CHECKER already typed `Nullable(String)` is one by
    // definition, whatever its syntax — the probes below each infer
    // the same fact from one shape (a let's init, a param's
    // annotation, an element load), and a class field read matched
    // none of them, so `typeof k.p` on `p?: string` answered
    // "string" for an undefined. Asking the type covers every
    // position at once, including the ones no probe was written for.
    if matches!(
        ctx.expr_types.get(&eid),
        Some(crate::check::Type::Nullable(inner, _)) if **inner == crate::check::Type::String
    ) {
        return true;
    }
    if callee_falls_through(ctx, eid) {
        return true;
    }
    if matches!(
        awaited_promise_inner(ctx, eid),
        Some(crate::check::Type::String)
    ) {
        return true;
    }
    match ctx.ast.get_expr(eid) {
        Expr::Ident(n) => ctx.nullable_str_lets.contains(n),
        // A `string` slot's own undefined IS the sentinel, spelled at
        // the source (a generator's completion value, rotation 640).
        Expr::UndefSlot(a) => a == "string",
        // 660 residual — a `string[]` element slot may hold the Str
        // sentinel (an OOB string-index read pushed/stored into the
        // array), so any Str-array index read routes the same as a
        // nullable-arr element load: typeof takes the two-state
        // runtime branch, the eq fast path declines to the identity-
        // aware compare, `.length` guards. Over-broad for in-range
        // reads — one well-predicted runtime call, never wrong.
        Expr::Index { obj, index } => {
            // a literal key on a struct reads the field it names
            literal_field_read(ctx, *obj, *index)
                .is_some_and(|k| ctx.nullable_str_fields.contains(&k))
                || is_nullable_arr_source(ctx, *obj)
                || matches!(
                    ctx.expr_types.get(obj),
                    Some(crate::check::Type::Array(elem)) if **elem == crate::check::Type::String
                )
        }
        // RFC 20260707 residual chunk — `process.env.X` answers the
        // undefined sentinel on a missing var (chunk 644 producer),
        // so a `.length` load on it (direct or via a let alias)
        // must guard. Same for `sym.description` on the static
        // Symbol lane — `Symbol()` answers the sentinel (§20.4.3.2),
        // so typeof / eq / `.length` consumers take the identity-
        // aware branch.
        Expr::Member { obj, name } => {
            if name == "description"
                && matches!(ctx.expr_types.get(obj), Some(crate::check::Type::Symbol))
            {
                return true;
            }
            // A field some write handed the Str sentinel — the name
            // set `undef_f64_fields` collects for this predicate.
            if ctx
                .nullable_str_fields
                .contains(torajs_wtf8::Wtf8::new(name))
            {
                return true;
            }
            if let Expr::Member { obj: inner, name } = ctx.ast.get_expr(*obj) {
                name == "env" && matches!(ctx.ast.get_expr(*inner), Expr::Ident(n) if is_process(n))
            } else {
                false
            }
        }
        // `x!` / `x as T` are type-side identities (`!` encodes as
        // `As { ty_ann: "__nonnull__" }`) — the runtime value flows
        // through unchanged, so nullability does too.
        Expr::As { expr, .. } => is_nullable_str_source(ctx, *expr),
        // rotation 184 — `d.toJSON()` on a Date answers Str-slot
        // NULL (JS null) for an invalid date (§21.4.4.37 steps 2-3),
        // so typeof / eq / `.length` consumers take the identity-
        // aware branch. RFC 20260722-find-miss chunk A — a
        // `string[].find/findLast` miss answers the undefined
        // sentinel, so the same consumers route identity-aware.
        Expr::Call { callee, .. } => match ctx.ast.get_expr(*callee) {
            Expr::Member { obj, name } if name == "toJSON" => {
                matches!(ctx.expr_types.get(obj), Some(crate::check::Type::Date))
            }
            // §25.5.2 — `JSON.stringify` answers undefined for a value
            // with no JSON representation (undefined itself, a
            // callable, a symbol), and the value lane already returns
            // it. Its static type stays `String` on purpose: that is
            // what TS's lib.d.ts declares, and a stricter one would
            // refuse `JSON.stringify(x).length`, which bun runs. So the
            // undefined-ness is carried HERE — the consumers that
            // cannot be answered from the static type alone (typeof,
            // eq, `.length`) take their identity-aware branch, and
            // `typeof JSON.stringify(undefined)` stops folding to
            // "string".
            Expr::Member { obj, name } if name == "stringify" => {
                matches!(ctx.ast.get_expr(*obj), Expr::Ident(n) if n == "JSON")
            }
            // `at` out of range, a `find` miss and `pop` / `shift` on an
            // empty array answer undefined too (§23.1.3.1 step 6,
            // §23.1.3.20 step 4.a, §23.1.3.25 step 3.a), and the Str
            // slot spells that as the same immortal cell.
            Expr::Member { obj, name } if crate::ast::elem_call_miss::elem_call_may_miss(name) => {
                matches!(
                    ctx.expr_types.get(obj),
                    Some(crate::check::Type::Array(elem)) if **elem == crate::check::Type::String
                )
            }
            _ => false,
        },
        _ => false,
    }
}

/// RFC 20260722-find-miss-undefined-sentinel chunk B — true when a
/// refcounted-pointer expression may hold the generic immortal
/// undefined cell: the checker's `Nullable` typing (the C2b
/// optional-field producer), a read past the end or a `find` miss on
/// an array of such elements, a field of such a type (the class
/// factory seeds it with the cell), or a binding recorded in
/// `ctx.undefable_heap_lets` (let-init of those shapes,
/// alias-propagated). Over-broad for hit-path reads — one
/// well-predicted cmp, never wrong.
pub(crate) fn is_undefable_heap_source(ctx: &LowerCtx<'_>, eid: ExprId) -> bool {
    undefable_heap(ctx, eid, true)
}

/// [`is_undefable_heap_source`], asking the live-field census about a
/// read only when `census` is set.
fn undefable_heap(ctx: &LowerCtx<'_>, eid: ExprId, census: bool) -> bool {
    use crate::check::Type;
    if ctx.proofs.member_proven(eid) {
        return false;
    }
    // a binding or a call result the census did not prove live: a
    // narrowing a call has since undone hands NULL to a slot of a
    // non-nullable type (§13.3.2.1 throws on the member read); so does
    // an operand an operator passes on as its own value
    if callee_falls_through(ctx, eid)
        || awaited_promise_inner(ctx, eid).is_some_and(spells_undef_with_generic_cell)
        || matches!(ctx.expr_types.get(&eid), Some(Type::Nullable(_, _)))
        || (census && ctx.proofs.unproven_read(eid))
        || (passed_through(ctx.ast, eid).into_iter().flatten())
            .any(|e| undefable_heap(ctx, e, census))
    {
        return true;
    }
    match ctx.ast.get_expr(eid) {
        Expr::Ident(n) => ctx.undefable_heap_lets.contains(n),
        // Reading past the end answers the same immortal cell a miss
        // does — the mirror of `is_undef_f64_source`'s Index arm, for
        // the element families that have a cell to answer with.
        Expr::Index { obj, .. } | Expr::OptIndex { obj, .. } => heap_elem_array(ctx, *obj),
        Expr::Call { callee, .. } => call_cell::call_answers_cell(ctx, *callee),
        // A field read. The class factory seeds a field of one of these
        // types with that same immortal cell (`default_init_for_type`),
        // and it stays there until something writes the field — so a
        // field is undefable for exactly the reason an optional one is,
        // and the two were answering differently: `c.d === undefined`
        // agreed the field held `undefined` while `typeof c.d` read the
        // slot's static type and said "object". `expr_types` carries the
        // declared field type here, which is the question being asked.
        // A field the whole-program census proved live holds a cell
        // at every read (`ssa_lower_pass_0_5::live_field_census`).
        Expr::Member { obj, name } => {
            !ctx.proofs.field_is_live(ctx.expr_types.get(obj), name)
                && ctx
                    .expr_types
                    .get(&eid)
                    .is_some_and(spells_undef_with_generic_cell)
        }
        Expr::OptChain { .. } => ctx
            .expr_types
            .get(&eid)
            .is_some_and(spells_undef_with_generic_cell),
        // out of `any` into one heap layout the assertion lands an
        // `undefined` it holds as that layout's cell (`lower_as_cast`)
        Expr::As { expr, .. } => {
            (matches!(ctx.expr_types.get(expr), Some(Type::Any))
                && (ctx.expr_types.get(&eid))
                    .and_then(crate::ssa_lower_recv_face::monomorphic_face)
                    .is_some())
                || undefable_heap(ctx, *expr, census)
        }
        _ => false,
    }
}

/// True when `obj` is an array whose elements spell `undefined` with
/// the generic immortal cell.
fn heap_elem_array(ctx: &LowerCtx<'_>, obj: ExprId) -> bool {
    matches!(
        ctx.expr_types.get(&obj),
        Some(crate::check::Type::Array(elem)) if spells_undef_with_generic_cell(elem)
    )
}

/// RFC 20260707 residual chunk — true when a Substr-typed
/// expression may hold the Substr-shaped undefined sentinel
/// (string INDEX read, OOB → sentinel): `s[i]` on a string-typed
/// receiver, or a binding recorded in `ctx.undefable_substr_lets`
/// (let-init of that shape, alias-propagated). Over-broad for
/// in-range reads — one runtime call instead of the inline byte
/// walk, never wrong.
pub(crate) fn is_undefable_substr_source(ctx: &LowerCtx<'_>, eid: ExprId) -> bool {
    match ctx.ast.get_expr(eid) {
        Expr::Ident(n) => ctx.undefable_substr_lets.contains(n),
        Expr::Index { obj, .. } => {
            matches!(ctx.expr_types.get(obj), Some(crate::check::Type::String))
        }
        Expr::As { expr, .. } => is_undefable_substr_source(ctx, *expr),
        _ => false,
    }
}
