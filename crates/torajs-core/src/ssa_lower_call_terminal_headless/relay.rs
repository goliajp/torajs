//! The calls that forward a count (and a buffer) they were handed
//! rather than the one their own arguments spell: the `__forward_` /
//! `__fwdrecv_` relays, the class factory's call to its constructor,
//! and a `__dispatch_` stub's call to its slot's row.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// H1 — 1 when the callee is a head-less T-31 body (hidden argc at
/// sig position 0), 0 otherwise. Keyed by name — the mono retarget
/// name when the checker recorded one (clones are mirrored into the
/// side table), the direct Ident otherwise. Non-Ident callees can't
/// reach a head-less body (value escapes ride the `__forward_` relay,
/// itself an env-first closure).
/// `__forward_<f>` is a TRANSPARENT relay minted for a value escape
/// of `f`; when its body's forwarding call reaches a head-less
/// callee, the hidden argc slot must carry the relay's OWN runtime
/// argc (the S1 hidden param every env-first closure receives), not
/// the relay's declared arity — `(f as any)(1, 2, 3)` reaches `f`
/// through the relay and `arguments.length` must answer 3. Any
/// other caller keeps the static count (`args.len()`).
///
/// `packed` — how many argv slots this call packed for an argv-face
/// callee. The relay's forwarding call packs exactly its declared
/// arguments, so a runtime argc above that count names slots the
/// buffer does not hold: the count clamps to `packed`, or the body's
/// materialize would read past the stack slab. (The clamp changes
/// nothing on the routes that matter — an any-world call never
/// reaches the relay body since rotation 625, its adapter enters the
/// target directly with the true list, and a typed direct call's
/// argc is the declared count by construction — but the checker
/// admits `[n][0](12)` on a zero-param closure face, and that site
/// printed a garbage string.) A length-only callee has no buffer and
/// keeps the true count.
pub(crate) fn forwarded_argc(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    packed: Option<usize>,
) -> Option<Operand> {
    let crate::ast::Expr::Ident(callee_name) = ctx.ast.get_expr(callee) else {
        return None;
    };
    // the factory hands its constructor the caller's own buffer, and
    // so does a `__dispatch_` stub its slot's row, so the count needs
    // no cap
    if is_factory_relay(ctx, callee_name) || is_stub_argv_relay(ctx, callee_name) {
        return load_local(ctx, "__torajs_argc");
    }
    // A receiver-first relay (`__fwdrecv_`, rotation 649) forwards
    // its true count the same way; without it a `this`-reading
    // declaration at a thisArg callback position answered
    // `arguments.length` as its declared arity.
    let relay_of = ctx
        .f
        .name
        .strip_prefix("__forward_")
        .or_else(|| ctx.f.name.strip_prefix("__fwdrecv_"))
        .or_else(|| ctx.f.name.strip_prefix("__dispatch_"))?;
    // A this-reading (or lossy-slot) static's relay forwards to the
    // receiver-polymorphic twin under the mono's `__forward_` name
    // (`forwarder_synth::static_twin_target`), so the callee it
    // reaches is `__smany_<C>__<m>`, not the name the relay is minted
    // for. Matching the mono alone left that call on the static
    // count: `E.two(true, "x", ...arr)` on `static two(a: boolean,
    // b: string)` answered `arguments.length` as the declared 2.
    let forwards_to_callee =
        relay_of == callee_name.as_str() || ctx.ast.smany_twins.get(relay_of) == Some(callee_name);
    // a `__dispatch_` stub on the argc tier forwards to its slot's row
    // the same way: the stub shares the slot's signature, so its own
    // count is the one the row must answer
    let forwards_to_callee = forwards_to_callee
        || ctx.f.name.starts_with("__dispatch_") && callee_name.starts_with("__cm_");
    if !forwards_to_callee {
        return None;
    }
    let Operand::Value(v) = load_local(ctx, "__torajs_argc")? else {
        return None;
    };
    let Some(n) = packed else {
        return Some(Operand::Value(v));
    };
    // The cap guards the callee's materialize against reading past
    // the relay's packed buffer. A length-only this-first body is on
    // the argc tier alone since rotation 650 (`packed` is None for
    // it, the branch above), so a typed HOF site reaching it through
    // `__fwdrecv_` answers the true count; rotation 649 had measured
    // lifting the cap while such a body still took the argv channel,
    // and `[7].map(t, o)` died on the over-read.
    Some(Operand::Value(emit_min_const(ctx, v, n as i64)))
}

/// The class factory's call to its own constructor
/// (`__new_<C>` → `__cm_<C>__ctor`) while the factory carries the
/// constructor's channel (`arguments_object_ctor_factory`): the
/// count and values the constructor's `arguments` describes are the
/// ones the `new` site passed the factory, not the factory's declared
/// parameters.
fn is_factory_relay(ctx: &LowerCtx<'_>, callee_name: &str) -> bool {
    // the factory's `$$` clones (the construct channel's all-`any`
    // twin) relay to the template's constructor name
    let factory = ctx.f.name.split_once("$$").map_or(&*ctx.f.name, |(f, _)| f);
    factory.strip_prefix("__new_").is_some_and(|c| {
        callee_name
            .strip_prefix("__cm_")
            .and_then(|r| r.strip_suffix("__ctor"))
            == Some(c)
    }) && ctx.ast.headless_argc_fns.contains(&ctx.f.name)
}

/// A `__dispatch_` stub's call to its slot's row while the slot
/// carries the argv pointer: the stub was handed every value its
/// caller wrote, and the row's `arguments` describes those, not the
/// stub's declared parameters it forwards positionally.
fn is_stub_argv_relay(ctx: &LowerCtx<'_>, callee_name: &str) -> bool {
    ctx.f.name.starts_with("__dispatch_")
        && callee_name.starts_with("__cm_")
        && ctx.ast.this_first_argv_fns.contains_key(callee_name)
}

/// The argv buffer a factory relay or a `__dispatch_` stub forwards
/// instead of packing one (see [`is_factory_relay`],
/// [`is_stub_argv_relay`]). `None` off those calls. Either caller is
/// on its callee's tier, so it holds the buffer local itself; a call
/// that forwarded less would cut the values `arguments` reads.
pub(crate) fn factory_relay_argv(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
) -> Option<(Operand, usize)> {
    let crate::ast::Expr::Ident(callee_name) = ctx.ast.get_expr(callee) else {
        return None;
    };
    if !is_factory_relay(ctx, callee_name) && !is_stub_argv_relay(ctx, callee_name) {
        return None;
    }
    let Some(buf) = load_local(ctx, "__torajs_argv") else {
        panic!(
            "ssa-lower: `{}` relays to `{callee_name}` on its argv tier but holds no \
             `__torajs_argv` local to forward",
            ctx.f.name
        );
    };
    // the slot count only feeds the relay cap, which a factory skips
    Some((buf, 0))
}

fn load_local(ctx: &mut LowerCtx<'_>, name: &str) -> Option<Operand> {
    let info = ctx.locals.get(name)?;
    let (slot, ty) = (info.slot, info.ty);
    let cur_block = ctx.cur_block;
    let v = ctx.f.append_inst(
        cur_block,
        InstKind::Load(ty, Operand::Value(slot), 0),
        ty,
        None,
    );
    Some(Operand::Value(v))
}

/// `min(v, n)` without a select: `n + ((v - n) & ((v - n) >> 63))`
/// — the difference's sign mask keeps it only when negative.
fn emit_min_const(ctx: &mut LowerCtx<'_>, v: crate::ssa::ValueId, n: i64) -> crate::ssa::ValueId {
    use crate::ssa::BinOp;
    let b = ctx.cur_block;
    let d = ctx.f.append_inst(
        b,
        InstKind::BinOp(BinOp::Sub, Operand::Value(v), Operand::ConstI64(n)),
        Type::I64,
        None,
    );
    let mask = ctx.f.append_inst(
        b,
        InstKind::BinOp(BinOp::AShr, Operand::Value(d), Operand::ConstI64(63)),
        Type::I64,
        None,
    );
    let neg = ctx.f.append_inst(
        b,
        InstKind::BinOp(BinOp::And, Operand::Value(d), Operand::Value(mask)),
        Type::I64,
        None,
    );
    ctx.f.append_inst(
        b,
        InstKind::BinOp(BinOp::Add, Operand::ConstI64(n), Operand::Value(neg)),
        Type::I64,
        None,
    )
}
