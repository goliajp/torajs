//! `setTimeout` / `setInterval` / `clearTimeout` / `clearInterval` —
//! the bare-name timer calls (the checker's arm is in
//! `check_type_of_call_bare_globals`).
//!
//! Each call boxes its whole argument list into an any-lane argv and
//! hands it to the torajs-timer kernel: the callback is called through
//! the any lane when the timer fires, with the arguments after the
//! delay, so whatever the program passes (a closure, a named function,
//! an `any`) takes the same path. The kernels are declared only in a
//! program that names one of the four ([`declare`]): a declaration
//! takes a module function index that later symbol names spell.

use crate::ast::ExprId;
use crate::ssa::id_hash::HashMap;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};
use crate::ssa_lower_any_method_call::pack_any_argv;

const SET_SYM: &str = "__torajs_timer_set";
const CLEAR_SYM: &str = "__torajs_timer_clear";

/// Whether `name` is one of the four timer globals.
pub(crate) fn is_timer_name(name: &str) -> bool {
    matches!(
        name,
        "setTimeout" | "setInterval" | "clearTimeout" | "clearInterval"
    )
}

/// (argv Ptr, argc I64, repeat I64) → owned Any, the Timeout cell, or
/// undefined with a TypeError pending; (argv Ptr, argc I64) → nothing.
/// Both borrow the argv.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    let set_args = [Type::Ptr, Type::I64, Type::I64];
    declare_intrinsic(module, fn_table, SET_SYM, &set_args, Type::Any);
    let clear_args = [Type::Ptr, Type::I64];
    declare_intrinsic(module, fn_table, CLEAR_SYM, &clear_args, Type::Void);
}

/// Lower a call of the timer global `name` (one [`is_timer_name`]
/// answers for).
pub(crate) fn lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Operand {
    let packed = pack_any_argv(ctx, args);
    let argv = Operand::Value(packed.argv);
    let argc = Operand::ConstI64(args.len() as i64);
    if name.starts_with("clear") {
        let clear = ctx.fn_table[CLEAR_SYM];
        let b = ctx.cur_block;
        ctx.f
            .append_void(b, InstKind::Call(clear, vec![argv, argc]));
        packed.release(ctx);
        return Operand::ConstI64(0);
    }
    let repeat = Operand::ConstI64(i64::from(name == "setInterval"));
    let set = ctx.fn_table[SET_SYM];
    let timer = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(set, vec![argv, argc, repeat]),
        Type::Any,
        None,
    );
    packed.release(ctx);
    // a callback that is not callable leaves a TypeError pending
    ctx.emit_throw_check_owned(None, Operand::Value(timer), Type::Any);
    Operand::Value(timer)
}
