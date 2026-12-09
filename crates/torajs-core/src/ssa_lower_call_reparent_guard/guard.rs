//! The tests that send a typed call off its static path: a raised bit
//! of the receiver's class in the class-touched table, a raised
//! `FLAG_OBJ_USER_PROTO`, and an own property of the method's name in
//! the instance's expando dict.

use crate::ssa::{GlobalTarget, RuntimeStatic};
use crate::ssa::{IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

/// `FLAG_OBJ_USER_PROTO` in the u32 header word at +4 (the u16 flags
/// are its high half).
const USER_PROTO_BIT: i32 = (torajs_abi::FLAG_OBJ_USER_PROTO as i32) << 16;

/// What sends a call off the static path: a user write to a prototype
/// on the chain of the class whose slot `touched` names in the
/// class-touched table, a raised `FLAG_OBJ_USER_PROTO` (`reparent`),
/// an own property of the name `shadow` in the instance's expando dict.
#[derive(Clone, Copy)]
pub(super) struct Guard<'n> {
    pub(super) touched: Option<u32>,
    pub(super) reparent: bool,
    pub(super) shadow: Option<&'n str>,
}

impl Guard<'_> {
    /// Whether only an own property can send the call off: the taken
    /// branch then calls that entry (`own_entry_call`), not the any
    /// lane's method dispatcher.
    pub(super) fn own_entry_only(&self) -> bool {
        !self.reparent && self.shadow.is_some()
    }
}

/// `recv.name(argv…)` with struct `recv`'s own expando entry `name` as
/// the callee and `recv` as `this`; `argv` holds `argc` borrowed
/// boxes. Answers the OWNED Any.
pub(super) fn own_entry_call(
    ctx: &mut LowerCtx<'_>,
    recv: Operand,
    name: &str,
    argv: Operand,
    argc: usize,
) -> crate::ssa::ValueId {
    let name_str = ctx.intern_string_literal(name);
    ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(
            ctx.intrinsics.struct_expando.own_method_call,
            vec![
                recv,
                Operand::ConstI64(torajs_rc::any_method_id(name)),
                Operand::Value(name_str),
                argv,
                Operand::ConstI64(argc as i64),
            ],
        ),
        Type::Any,
        None,
    )
}

/// Branch on `guard` over struct `recv`: `(taken, clear, join)`.
/// Leaves `cur_block` terminated.
pub(super) fn split_on_guard(
    ctx: &mut LowerCtx<'_>,
    recv: &Operand,
    guard: Guard<'_>,
) -> (
    crate::ssa::BlockId,
    crate::ssa::BlockId,
    crate::ssa::BlockId,
) {
    let (dyn_blk, static_blk, join_blk) = (ctx.f.add_block(), ctx.f.add_block(), ctx.f.add_block());
    if let Some(slot) = guard.touched {
        let next = match guard.reparent || guard.shadow.is_some() {
            true => ctx.f.add_block(),
            false => static_blk,
        };
        let hit = class_touched(ctx, slot);
        cond_br(ctx, hit, dyn_blk, next);
        ctx.cur_block = next;
    }
    if guard.reparent {
        let next = match guard.shadow {
            Some(_) => ctx.f.add_block(),
            None => static_blk,
        };
        let hit = user_proto_raised(ctx, recv);
        cond_br(ctx, hit, dyn_blk, next);
        ctx.cur_block = next;
    }
    if let Some(name) = guard.shadow {
        own_key_branch(ctx, recv, name, dyn_blk, static_blk);
    }
    (dyn_blk, static_blk, join_blk)
}

fn cond_br(
    ctx: &mut LowerCtx<'_>,
    cond: Operand,
    then_blk: crate::ssa::BlockId,
    else_blk: crate::ssa::BlockId,
) {
    let cb = ctx.cur_block;
    ctx.f.set_term(
        cb,
        Terminator::CondBr {
            cond,
            then_blk,
            else_blk,
        },
    );
}

/// Branch to `hit` when struct `recv` holds an own `name` in its
/// expando dict, else to `miss`: a cell with no dict holds none.
fn own_key_branch(
    ctx: &mut LowerCtx<'_>,
    recv: &Operand,
    name: &str,
    hit: crate::ssa::BlockId,
    miss: crate::ssa::BlockId,
) {
    let props = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::Ptr, *recv, crate::ssa_lower::OBJ_PROPS_OFF),
        Type::Ptr,
        None,
    );
    let some = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Ne, Operand::Value(props), Operand::ConstPtrNull),
        Type::Bool,
        None,
    );
    let ask = ctx.f.add_block();
    cond_br(ctx, Operand::Value(some), ask, miss);
    ctx.cur_block = ask;
    let key = ctx.intern_string_literal(name);
    let has = ctx.f.append_inst(
        ask,
        InstKind::call(
            ctx.intrinsics.dynobj_has,
            vec![Operand::Value(props), Operand::Value(key)],
        ),
        Type::I32,
        None,
    );
    let own = ctx.f.append_inst(
        ask,
        InstKind::ICmp(IPred::Ne, Operand::Value(has), Operand::ConstI32(0)),
        Type::Bool,
        None,
    );
    cond_br(ctx, Operand::Value(own), hit, miss);
}

/// Whether slot `slot` of the class-touched table carries
/// `CLASS_TOUCHED_PROTO`: one load at a constant offset, no call.
fn class_touched(ctx: &mut LowerCtx<'_>, slot: u32) -> Operand {
    let table = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::ClassTouched)),
        Type::Ptr,
        None,
    );
    let word = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I32, Operand::Value(table), u64::from(slot) * 4),
        Type::I32,
        None,
    );
    let masked = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BinOp(
            crate::ssa::BinOp::And,
            Operand::Value(word),
            Operand::ConstI32(torajs_abi::dynobj::CLASS_TOUCHED_PROTO as i32),
        ),
        Type::I32,
        None,
    );
    let hit = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Ne, Operand::Value(masked), Operand::ConstI32(0)),
        Type::Bool,
        None,
    );
    Operand::Value(hit)
}

/// Whether struct `recv` carries `FLAG_OBJ_USER_PROTO`.
fn user_proto_raised(ctx: &mut LowerCtx<'_>, recv: &Operand) -> Operand {
    let hdr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I32, *recv, 4),
        Type::I32,
        None,
    );
    let masked = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BinOp(
            crate::ssa::BinOp::And,
            Operand::Value(hdr),
            Operand::ConstI32(USER_PROTO_BIT),
        ),
        Type::I32,
        None,
    );
    let hit = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Ne, Operand::Value(masked), Operand::ConstI32(0)),
        Type::Bool,
        None,
    );
    Operand::Value(hit)
}
