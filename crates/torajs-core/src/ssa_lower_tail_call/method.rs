//! A method call in tail position through the any-receiver lane:
//! `return o.m(args…)` in a strict body, where `o` is an `any` value.
//!
//! The ordinary call hands the receiver, method name and a frame argv
//! to `__torajs_any_method_call`, which looks the method up and calls
//! it from its own frame. Here `__torajs_any_tail_method` resolves the
//! call without making it and answers the value to enter with; the
//! frame's locals are released, the arguments go to
//! `__torajs_tail_argv`, and the call of the entry is the last thing
//! the function does.
//!
//! A method read off an object is held by the object, which the
//! callee can change while it runs, so the call keeps a reference on
//! what it enters. When that is a plain closure of the function the
//! site sits in and the function has an owned copy
//! (`ssa_lower_tail_call::own`), the resolver answers the closure and
//! the site enters the copy, which takes the reference over, and the
//! frame goes. Anything else answers the receiver, which the site
//! hands to `__torajs_any_tail_method_shim` together with the method:
//! it makes the ordinary method call and releases the receiver after
//! it. The method rides past the adapter ABI's three arguments, which
//! the copy's entry never reads.
//!
//! A function without an owned copy keeps the ordinary call: the shim
//! would hold a frame per round just as `__torajs_any_method_call` does.

use torajs_rc::any_method_id;

use super::entry::own_addrs;
use super::{emit_bare_probe, lower_slots, store_slots};
use crate::ast::ExprId;
use crate::ssa::{
    IPred, InstKind, Operand, TAIL_ARGV_SYM, TAIL_METHOD_SHIM_SYM, TAIL_METHOD_SYM, Terminator,
    Type, ValueId,
};
use crate::ssa_lower::LowerCtx;

/// The receiver half of the method call: its expression, its value,
/// the throw-path token of an owned one, and the variable slot the
/// ordinary call passes.
pub(crate) type Receiver = (ExprId, Operand, Option<usize>, Operand);

/// Lower the method call `recv.name(args…)` the `return` marked: `Ok`
/// with its result when it takes the tail form, else `Err` with the
/// ordinary call's result, the receiver still parked for the caller
/// to finish as it finishes any method call.
pub(crate) fn emit(
    ctx: &mut LowerCtx<'_>,
    (obj, recv, recv_tok, recv_slot): Receiver,
    name: &str,
    args: &[ExprId],
) -> Result<Operand, ValueId> {
    ctx.temps.tail.call = None;
    let id = any_method_id(name);
    // the link's hook judgment reads these off direct calls only: an
    // accessor definer can install a ToPrimitive hook
    if (torajs_rc::ANY_METHOD_DEFINE_GETTER..=torajs_rc::ANY_METHOD_LOOKUP_SETTER).contains(&id) {
        let ordinary = crate::ssa_lower_any_method_call::emit_any_method_call;
        return Err(ordinary(ctx, recv, name, recv_slot, args));
    }
    // `site` offers a method call only to a function with an owned copy
    let Some((body, own)) = own_addrs(ctx) else {
        let ordinary = crate::ssa_lower_any_method_call::emit_any_method_call;
        return Err(ordinary(ctx, recv, name, recv_slot, args));
    };
    let mid = Operand::ConstI64(id);
    let name_str = Operand::Value(ctx.intern_string_literal(name));
    let argc = Operand::ConstI64(args.len() as i64);
    let slots = match lower_slots(ctx, args) {
        Ok(slots) => slots,
        Err(packed) => {
            let argv = Operand::Value(packed.argv);
            let call = vec![
                recv,
                mid,
                name_str,
                Operand::ConstI64(0),
                recv_slot,
                argv,
                argc,
            ];
            let result = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::call(ctx.intrinsics.any_method_call, call),
                Type::Any,
                None,
            );
            packed.release(ctx);
            return Err(result);
        }
    };
    let callee = call_global(
        ctx,
        TAIL_METHOD_SYM,
        (
            vec![Type::Any, Type::I64, Type::Ptr, Type::I64, Type::Ptr],
            Type::Any,
        ),
        // the mid rides here for the link's dispatch judgment
        vec![recv, mid, name_str, argc, body],
    );
    let shim = global(ctx, TAIL_METHOD_SHIM_SYM);
    // the resolver answers the receiver itself unless it found a
    // closure of this function
    let entry = pick_entry(ctx, (callee, recv), shim, own);
    ctx.unpark_owned_temp(recv_tok);
    ctx.release_owned_temp(obj, &recv);
    ctx.emit_drops_for_owned_locals();
    let argv = global(ctx, TAIL_ARGV_SYM);
    store_slots(ctx, &slots, argv);
    let sig = crate::ssa_lower::intern_fn_sig(
        ctx.fn_sigs,
        vec![Type::Any, Type::Ptr, Type::I64, Type::I64, Type::Ptr],
        Type::Any,
    );
    let call = vec![
        Operand::Value(callee),
        Operand::Value(argv),
        argc,
        mid,
        name_str,
    ];
    let result = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::CallIndirect(
            crate::ssa::IndirectTag::transitional_user(),
            sig,
            entry,
            call,
        ),
        Type::Any,
        None,
    );
    emit_bare_probe(ctx);
    ctx.temps.tail.taken = true;
    Ok(Operand::Value(result))
}

/// `shim` when the resolver answered the receiver itself, else `own`.
fn pick_entry(
    ctx: &mut LowerCtx<'_>,
    (callee, recv): (ValueId, Operand),
    shim: ValueId,
    own: Operand,
) -> Operand {
    let slot = ctx.alloca(Type::Ptr, None);
    let b = ctx.cur_block;
    ctx.f
        .append_void(b, InstKind::Store(own, Operand::Value(slot), 0));
    let test = InstKind::ICmp(IPred::Eq, Operand::Value(callee), recv);
    let same = ctx.f.append_inst(b, test, Type::Bool, None);
    let to_shim = ctx.f.add_block();
    let join = ctx.f.add_block();
    ctx.f.set_term(
        b,
        Terminator::CondBr {
            cond: Operand::Value(same),
            then_blk: to_shim,
            else_blk: join,
        },
    );
    let store = InstKind::Store(Operand::Value(shim), Operand::Value(slot), 0);
    ctx.f.append_void(to_shim, store);
    ctx.f.set_term(to_shim, Terminator::Br(join));
    ctx.cur_block = join;
    let load = InstKind::Load(Type::Ptr, Operand::Value(slot), 0);
    Operand::Value(ctx.f.append_inst(join, load, Type::Ptr, None))
}

fn global(ctx: &mut LowerCtx<'_>, sym: &str) -> ValueId {
    ctx.f.append_inst(
        ctx.cur_block,
        InstKind::GlobalRef(sym.into()),
        Type::Ptr,
        None,
    )
}

/// Call the runtime function `sym` through its address, as every tail
/// resolver is called: a module without such a site declares nothing.
fn call_global(
    ctx: &mut LowerCtx<'_>,
    sym: &str,
    (params, ret): (Vec<Type>, Type),
    args: Vec<Operand>,
) -> ValueId {
    let f = global(ctx, sym);
    let sig = crate::ssa_lower::intern_fn_sig(ctx.fn_sigs, params, ret);
    ctx.f.append_inst(
        ctx.cur_block,
        InstKind::CallIndirect(
            crate::ssa::IndirectTag::transitional_rt(),
            sig,
            Operand::Value(f),
            args,
        ),
        ret,
        None,
    )
}
