//! `setTimeout` / `setInterval` / `clearTimeout` / `clearInterval` /
//! `setImmediate` / `clearImmediate` — the bare-name timer calls (the checker's arm is in
//! `check_type_of_call_bare_globals`).
//!
//! Each call boxes its whole argument list into an any-lane argv and
//! hands it to the torajs-timer kernel: the callback is called through
//! the any lane when the timer fires, with the arguments after the
//! delay, so whatever the program passes (a closure, a named function,
//! an `any`) takes the same path. The kernels are declared only in a
//! program that names one of the six ([`declare`]; the immediate
//! kernels only where it names one of those two, [`declare_immediates`]): a declaration
//! takes a module function index that later symbol names spell.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};
use crate::ssa_lower_any_method_call::pack_any_argv;

const SET_SYM: &str = "__torajs_timer_set";
const CLEAR_SYM: &str = "__torajs_timer_clear";
const FN_SYM: &str = "__torajs_timer_fn";
const ON_GLOBAL_SYM: &str = "__torajs_timer_on_global";
const IMMEDIATE_SET_SYM: &str = "__torajs_immediate_set";
const IMMEDIATE_CLEAR_SYM: &str = "__torajs_immediate_clear";

/// Whether `name` is one of the six timer globals.
pub(crate) fn is_timer_name(name: &str) -> bool {
    matches!(
        name,
        "setTimeout"
            | "setInterval"
            | "clearTimeout"
            | "clearInterval"
            | "setImmediate"
            | "clearImmediate"
    )
}

/// Whether `name` is `setImmediate` or `clearImmediate`.
pub(crate) fn is_immediate_name(name: &str) -> bool {
    matches!(name, "setImmediate" | "clearImmediate")
}

/// The bytes of one of the six names, as a string literal spells it.
pub(crate) fn is_timer_spelling(s: &[u8]) -> bool {
    core::str::from_utf8(s).is_ok_and(is_timer_name)
}

/// () → nothing: put the six timer functions on the global object.
/// Declared only in a program that reads `globalThis` as a value and
/// spells a timer name (an identifier or a string literal), so that a
/// computed read of the global object finds them without every other
/// program carrying them.
pub(crate) fn declare_on_global(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    declare_intrinsic(module, fn_table, ON_GLOBAL_SYM, &[], Type::Void);
}

/// Before a `globalThis` value read in a program [`declare_on_global`]
/// declared for: the call that puts the timer functions on the object
/// (the read itself stays the usual one, which the dispatch judgment
/// keys on).
pub(crate) fn before_globalthis_read(ctx: &mut LowerCtx<'_>) {
    if let Some(f) = ctx.fn_table.kernel(ON_GLOBAL_SYM) {
        let b = ctx.cur_block;
        ctx.f.append_void(b, InstKind::call(f, vec![]));
    }
}

/// (argv Ptr, argc I64, repeat I64) → owned Any, the Timeout cell, or
/// undefined with a TypeError pending; (argv Ptr, argc I64) → nothing,
/// both borrowing the argv; (kind I64) → the function as an owned Any.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    let set_args = [Type::Ptr, Type::I64, Type::I64];
    declare_intrinsic(module, fn_table, SET_SYM, &set_args, Type::Any);
    let clear_args = [Type::Ptr, Type::I64];
    declare_intrinsic(module, fn_table, CLEAR_SYM, &clear_args, Type::Void);
    declare_intrinsic(module, fn_table, FN_SYM, &[Type::I64], Type::Any);
}

/// (argv Ptr, argc I64) → owned Any, the immediate, or undefined with a
/// TypeError pending; (argv Ptr, argc I64) → nothing; both borrowing the
/// argv. Declared after [`declare`], in a program that names one of the
/// two immediate globals.
pub(crate) fn declare_immediates(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    let args = [Type::Ptr, Type::I64];
    declare_intrinsic(module, fn_table, IMMEDIATE_SET_SYM, &args, Type::Any);
    declare_intrinsic(module, fn_table, IMMEDIATE_CLEAR_SYM, &args, Type::Void);
}

/// A timer global read as a value (`const st = setTimeout`): its
/// function cell, an owned `any` the any lane calls into the same
/// kernel as a direct call. The checker typed the read `any`
/// (`check_type_of_ident`); a binding of the program's own of that
/// name has resolved before this.
pub(crate) fn try_value(ctx: &mut LowerCtx<'_>, name: &str) -> Option<Operand> {
    let kind = match name {
        "setTimeout" => 0,
        "setInterval" => 1,
        "clearTimeout" => 2,
        "clearInterval" => 3,
        "setImmediate" => 4,
        "clearImmediate" => 5,
        _ => return None,
    };
    if crate::ssa_lower_ident_global::user_binds(ctx, name) {
        return None;
    }
    let f = ctx
        .fn_table
        .kernel(FN_SYM)
        .expect("declared with its kernel");
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(f, vec![Operand::ConstI64(kind)]),
        Type::Any,
        None,
    );
    Some(Operand::Value(v))
}

/// Lower a call of the timer global `name` (one [`is_timer_name`]
/// answers for).
pub(crate) fn lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Operand {
    let packed = pack_any_argv(ctx, args);
    let argv = Operand::Value(packed.argv);
    let argc = Operand::ConstI64(args.len() as i64);
    if name.starts_with("clear") {
        let sym = if name == "clearImmediate" {
            IMMEDIATE_CLEAR_SYM
        } else {
            CLEAR_SYM
        };
        let clear = ctx.fn_table.kernel(sym).expect("declared with its kernel");
        let b = ctx.cur_block;
        ctx.f
            .append_void(b, InstKind::call(clear, vec![argv, argc]));
        packed.release(ctx);
        return Operand::ConstPtrNull;
    }
    let call = if name == "setImmediate" {
        InstKind::Call(
            ctx.fn_table
                .kernel(IMMEDIATE_SET_SYM)
                .expect("declared with its kernel")
                .into(),
            vec![argv, argc],
        )
    } else {
        let repeat = Operand::ConstI64(i64::from(name == "setInterval"));
        InstKind::Call(
            ctx.fn_table
                .kernel(SET_SYM)
                .expect("declared with its kernel")
                .into(),
            vec![argv, argc, repeat],
        )
    };
    let timer = ctx.f.append_inst(ctx.cur_block, call, Type::Any, None);
    packed.release(ctx);
    // a callback that is not callable leaves a TypeError pending
    ctx.emit_throw_check_owned(None, Operand::Value(timer), Type::Any);
    Operand::Value(timer)
}
