//! A call in tail position (§15.10.1 IsInTailPosition) through the
//! any lane: `return f(args…)` in a strict function body, where `f`
//! is an `any` value, or such a call in a tail position of the
//! `return`'s value (§15.10.2: an arm of a conditional, the right
//! operand of `&&`, `||`, `??` or of a comma), which `cond` and
//! `logical` lower to a `return` of its own.
//!
//! §15.10.3 PrepareForTailCall wants the caller's frame gone before
//! the callee runs. The ordinary any-call keeps it: its argv is a
//! frame alloca, the callee value and the boxes it made are released
//! after the call, and the runtime dispatcher calls the adapter from
//! a frame of its own. Here the frame's owned locals are released
//! before the call, the arguments go to the runtime's
//! `__torajs_tail_argv`, `__torajs_any_tail_entry` resolves the entry
//! (told whether the site holds a reference on the callee), and the
//! call is the last thing the function does, so codegen leaves
//! through it with a jump (compile/sibcall.rs).
//!
//! Every body borrows its arguments, so nothing the site owns can be
//! handed over: an argument qualifies only when it needs no release —
//! a box of an immediate, a template object the site cache keeps, or
//! an `any` parameter of the function the body borrows and never
//! writes, or writes only with a literal default (`forward`), which
//! the first caller that kept its frame still holds. Any other
//! argument keeps the ordinary call.
//!
//! The callee is borrowed the same way. A binding whose holder
//! outlives the frame — a parameter the caller passed, a capture the
//! closure's env keeps, the function's own name, a module global — is
//! handed over without a reference, as the ordinary call does.
//! Anything the frame holds (a local, a call's result) would die with
//! the frame while the callee runs, so the site keeps its reference
//! and the resolver answers a shim that makes the call and releases
//! it afterwards. A count above one proves nothing here: the other
//! holder can let go during the call. When the callee is a closure of
//! the function the site sits in and that function has an owned copy
//! (`ssa_lower_tail_call::own`), the resolver answers the copy instead,
//! which takes the reference over.

use crate::ast::{Expr, ExprId};
use crate::ssa::{GlobalTarget, RuntimeStatic};
use crate::ssa::{IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;

mod cond;
mod entry;
mod forward;
mod logical;
pub(crate) mod method;
pub(crate) mod own;
mod slots;

pub(crate) use cond::lower_join_return;
use entry::resolve_entry;
use slots::{lower_slots, store_slots};

/// The tail-call bookkeeping of a body whose parameters are bound:
/// an owned copy's env, and the defaulted parameters a tail call
/// passes on ([`forward`]).
pub(crate) fn enter_body(ctx: &mut LowerCtx<'_>, name: &str, body: &[crate::ast::Stmt]) {
    own::bind_owned_env(ctx, name);
    forward::note_defaulted_params(ctx, body);
}

/// The boxed adapters read this many argv slots.
const MAX_TAIL_ARGS: usize = 8;

/// The tail-position call the `return` being lowered hands to the any
/// lane, and whether the lane took it (its owned locals are released
/// and the call is in place).
#[derive(Default)]
pub(crate) struct TailSite {
    pub(crate) call: Option<ExprId>,
    pub(crate) taken: bool,
    /// The slots of the bindings whose holder outlives the frame:
    /// borrowed parameters, captures and the function's own name.
    pub(crate) outer: std::collections::HashSet<ValueId>,
    /// The borrowed parameters among them, which a tail call can pass
    /// on (`slots::needs_no_release`).
    pub(crate) params: std::collections::HashSet<ValueId>,
}

/// Record that the parameter in `slot` borrows from its caller, a
/// holder that outlives the frame (see the module doc).
pub(crate) fn note_outer_slot(ctx: &mut LowerCtx<'_>, slot: ValueId) {
    ctx.temps.tail.outer.insert(slot);
    ctx.temps.tail.params.insert(slot);
}

/// [`note_outer_slot`] for a binding the closure env holds. An owned
/// copy releases its env before a tail call leaves
/// (`ssa_lower_tail_call::own`), so there the env's bindings are the frame's.
pub(crate) fn note_env_slot(ctx: &mut LowerCtx<'_>, slot: ValueId) {
    if !ctx.scans.tail_own.lowering_copy() {
        ctx.temps.tail.outer.insert(slot);
    }
}

/// Whether `callee` names a binding whose holder outlives the frame:
/// a recorded parameter / capture / own-name slot, or a module global
/// no local shadows.
fn callee_outlives_frame(ctx: &LowerCtx<'_>, callee: ExprId) -> bool {
    let Expr::Ident(name) = ctx.ast.get_expr(callee) else {
        return false;
    };
    match ctx.locals.get(name) {
        Some(info) => ctx.temps.tail.outer.contains(&info.slot),
        None => ctx.globals.contains_key(name),
    }
}

/// The return value, offering the call it makes to the any lane's
/// tail-position form; `true` when the lane took it, having released
/// the frame's owned locals before the call.
pub(crate) fn lower_return_value(
    ctx: &mut LowerCtx<'_>,
    maybe: Option<ExprId>,
    lower: fn(&mut LowerCtx<'_>, ExprId) -> Operand,
) -> (Option<Operand>, bool) {
    ctx.temps.tail.call = maybe.and_then(|eid| site(ctx, eid));
    let v = maybe.map(|eid| lower(ctx, eid));
    ctx.temps.tail.call = None;
    (v, std::mem::take(&mut ctx.temps.tail.taken))
}

/// The call `return <eid>` makes in tail position, when the lane can
/// take it: a strict, synchronous body returning `any`, no enclosing
/// try / finally / for-of, and arguments whose types can box to
/// immediates (the lowered values are checked in [`emit`]), string
/// literals or a tagged template's site object.
pub(crate) fn site(ctx: &LowerCtx<'_>, eid: ExprId) -> Option<ExprId> {
    if !takes_tail_calls(ctx) {
        return None;
    }
    let Expr::Call { callee, args } = ctx.ast.get_expr(eid) else {
        return None;
    };
    // a method call qualifies when the function has an owned copy to
    // enter and the any-receiver lane takes it (see [`method`])
    let lane = || {
        !matches!(ctx.ast.get_expr(*callee), Expr::Member { .. })
            || (ctx.scans.tail_own.of(&ctx.f.name).is_some()
                && crate::ssa_lower_any_method_call::claims(ctx, *callee).is_some())
    };
    let fits = args.len() <= MAX_TAIL_ARGS
        && crate::ast::source_argc(ctx.ast, eid, args) <= MAX_TAIL_ARGS
        && lane()
        && args.iter().all(|&a| arg_type_fits(ctx, a));
    fits.then_some(eid)
}

/// Whether a `return` of this body is in tail position (§15.10.2 for
/// a strict, synchronous body) and its call can leave the frame: the
/// body returns `any`, and no try / finally / for-of encloses it.
fn takes_tail_calls(ctx: &LowerCtx<'_>) -> bool {
    ctx.f.ret == Type::Any
        && !ctx.is_main_fn
        && !ctx.suspend_body
        && ctx.try_stack.is_empty()
        && ctx.try_finally_stack.is_empty()
        && ctx.for_of_teardown_stack.is_empty()
        && !crate::ssa_lower_set_flavor::cur_fn_is_sloppy(ctx)
}

/// Whether `callee` is the method callee of the call the `return`
/// being lowered offers (see [`method`]).
pub(crate) fn method_site(ctx: &LowerCtx<'_>, callee: ExprId) -> bool {
    ctx.temps.tail.call.is_some_and(
        |c| matches!(ctx.ast.get_expr(c), Expr::Call { callee: m, .. } if *m == callee),
    )
}

fn arg_type_fits(ctx: &LowerCtx<'_>, a: ExprId) -> bool {
    use crate::ast::type_ann::literal::Lit;
    use crate::check::Type as T;
    // a string literal boxes to an immediate or to its static cell,
    // which no release touches
    if is_template_object(ctx, a) || matches!(ctx.ast.get_expr(a), Expr::String(_)) {
        return true;
    }
    matches!(
        ctx.expr_types.get(&a),
        Some(
            T::Any
                | T::Number
                | T::Boolean
                | T::Null
                | T::Undefined
                | T::Literal(Lit::Num(_) | Lit::Bool(_))
        )
    )
}

fn is_template_object(ctx: &LowerCtx<'_>, a: ExprId) -> bool {
    matches!(ctx.ast.get_expr(a), Expr::Call { callee, .. }
        if matches!(ctx.ast.get_expr(*callee),
            Expr::Ident(n) if n == crate::parser::TEMPLATE_OBJECT_CALLEE))
}

/// Lower the any-call `eid` the `return` marked. Answers the call's
/// result; the lane is taken unless an argument's lowered value turns
/// out to need a release, in which case the ordinary call is emitted
/// over the arguments already in hand.
pub(crate) fn emit(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    recv: Operand,
    args: &[ExprId],
) -> Operand {
    ctx.temps.tail.call = None;
    let recv_tok = ctx.park_owned_temp(callee, &recv);
    let argc = crate::ast::source_argc(ctx.ast, eid, args) as i64;
    let slots = match lower_slots(ctx, args) {
        Ok(slots) => slots,
        Err(packed) => {
            return crate::ssa_lower_any_call::finish(ctx, callee, recv, recv_tok, packed, argc);
        }
    };
    ctx.unpark_owned_temp(recv_tok);
    // a callee the frame holds keeps the site's reference through the
    // call (a borrowed one is retained before the locals let go of
    // it); one held outside the frame is borrowed as any call's is
    let borrowed = ctx.owned_temp_ty(callee, &recv).is_none();
    let owned = !(borrowed && callee_outlives_frame(ctx, callee));
    if owned && borrowed {
        let b = ctx.cur_block;
        ctx.emit_any_rc_inc_in(b, recv);
    }
    ctx.emit_drops_for_owned_locals();
    let argv = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::TailArgv)),
        Type::Ptr,
        None,
    );
    store_slots(ctx, &slots, argv);
    let entry = resolve_entry(ctx, recv, argc, owned);
    let sig = crate::ssa_lower::intern_fn_sig(
        ctx.fn_sigs,
        vec![Type::Any, Type::Ptr, Type::I64],
        Type::Any,
    );
    let call = vec![recv, Operand::Value(argv), Operand::ConstI64(argc)];
    let unknown = crate::ssa::Callee::Unknown;
    let (result, group) = ctx
        .call_user_indirect((sig, entry), call, Some(Type::Any), unknown)
        .split();
    ctx.check_always_with(group, emit_bare_probe);
    ctx.temps.tail.taken = true;
    Operand::Value(result)
}

/// The pending-throw probe after the call, whose propagate edge only
/// signals: the frame's locals were released before the call, and a
/// callee that throws answers a value nobody owns.
pub(super) fn emit_bare_probe(ctx: &mut LowerCtx<'_>) {
    let b = ctx.cur_block;
    let g = ctx.f.append_inst(
        b,
        InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::ThrowActive)),
        Type::Ptr,
        None,
    );
    let flag = ctx.f.append_inst(
        b,
        InstKind::Load(Type::I64, Operand::Value(g), 0),
        Type::I64,
        None,
    );
    let test = InstKind::ICmp(IPred::Ne, Operand::Value(flag), Operand::ConstI64(0));
    let c = ctx.f.append_inst(b, test, Type::Bool, None);
    let throw_blk = ctx.f.add_block();
    let cont = ctx.f.add_block();
    ctx.f.set_term(
        b,
        Terminator::CondBr {
            cond: Operand::Value(c),
            then_blk: throw_blk,
            else_blk: cont,
        },
    );
    ctx.cur_block = throw_blk;
    ctx.emit_propagate_ret();
    ctx.cur_block = cont;
}
