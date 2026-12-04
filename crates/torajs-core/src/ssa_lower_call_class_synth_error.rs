//! Error-family synthesis magics, carved out of
//! `ssa_lower_call_class_synth.rs` when the RFC 20260808 刀-4
//! species mark pushed the parent past the 500-line hard limit —
//! verbatim move. The four arms are the §20.5 surface: injected
//! error class prototype installs (`name` / `message` own data
//! properties), the root ctor's §20.5.1.1 body kernel, §20.5.2.1
//! Error.isError, and the native-error registry wire.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_class_synth_reify as reify;

/// `__torajs_error_ctor_init(this, message, options)` — the injected
/// Error ctor's whole body (§20.5.1.1 steps 3-5, `torajs-anyvalue`
/// `error_ctor`). The receiver is the typed instance pointer; both
/// arguments are the ctor's `any` params, borrowed by the kernel. Any
/// of its four observable steps may raise, so a throw check follows.
pub(crate) fn try_lower_error_ctor_init(
    ctx: &mut LowerCtx<'_>,
    args: &[ExprId],
) -> Option<Operand> {
    let [this, message, options] = args else {
        return None;
    };
    let recv = ctx.lower_expr(*this);
    let mut any_arg = |e: ExprId| {
        let v = ctx.lower_expr(e);
        match ctx.operand_ty(&v) {
            Type::Any => v,
            _ => ctx.box_to_any(v),
        }
    };
    let message = any_arg(*message);
    let options = any_arg(*options);
    let cur_block = ctx.cur_block;
    let init = ctx.intrinsics.error_ctor_init;
    ctx.f.append_void(
        cur_block,
        InstKind::call(init, vec![recv, message, options]),
    );
    ctx.emit_throw_check(None);
    Some(Operand::ConstI64(0))
}

/// `__torajs_error_proto_install("<C>")` (RFC 20260718 刀 1) —
/// resolve the injected error class's tag and hand runtime the
/// (tag, name Str) pair; it defines the §20.5.6.3/6.4 own `name` /
/// `message` data properties on `__proto_<C>`. Dropout (no tag)
/// lowers to nothing.
pub(crate) fn try_lower_error_proto_install(
    ctx: &mut LowerCtx<'_>,
    args: &[ExprId],
) -> Option<Operand> {
    if args.len() != 1 {
        return None;
    }
    let Expr::String(cname) = ctx.ast.get_expr(args[0]) else {
        return None;
    };
    let cname = cname.to_string_lossy_owned();
    let cname = cname.clone();
    let Some(tag) = ctx.class_name_to_tag.get(&cname).copied() else {
        return Some(Operand::ConstI64(0));
    };
    let name_op = ctx.lower_expr(args[0]);
    let cur_block = ctx.cur_block;
    let install = ctx.intrinsics.error_proto_install;
    ctx.f.append_void(
        cur_block,
        InstKind::call(install, vec![Operand::ConstI64(tag as i64), name_op]),
    );
    // The lowered Str literal is a caller-owned temp — the runtime
    // entries take their own stakes (rc_inc on the name value).
    let ty = ctx.operand_ty(&name_op);
    ctx.emit_drop_value(name_op, ty);
    // rotation 186 — the install defines name/message/toString onto
    // the prototype dynobj (may resize); refresh the module binding
    // from the written-back table.
    reify::emit_class_binding_writeback(ctx, &cname, tag, true);
    Some(Operand::ConstI64(0))
}

/// `__torajs_error_is_error(x)` (RFC 20260718 刀 3) — the injected
/// `Error.isError` static-method body: one Any operand in, Bool out.
/// The operand is borrowed by the runtime probe (a flag read), so no
/// ownership traffic — mirror of the genfn_chain arm's shape.
pub(crate) fn try_lower_error_is_error(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    if args.len() != 1 {
        return None;
    }
    let v_op = ctx.lower_expr(args[0]);
    let cur_block = ctx.cur_block;
    let probe = ctx.intrinsics.error_is_error;
    let v = ctx.f.append_inst(
        cur_block,
        InstKind::call(probe, vec![v_op]),
        Type::Bool,
        None,
    );
    Some(Operand::Value(v))
}

pub(crate) fn try_lower_register_native_error(
    ctx: &mut LowerCtx<'_>,
    args: &[ExprId],
) -> Option<Operand> {
    if args.len() != 1 {
        return None;
    }
    let Expr::String(cname) = ctx.ast.get_expr(args[0]) else {
        return None;
    };
    let cname = cname.to_string_lossy_owned();
    let cname = cname.clone();
    let slot: i64 = match cname.as_str() {
        "Error" => 0,
        "TypeError" => 1,
        "RangeError" => 2,
        // RFC 20260718-error-message-own-prop 刀 3 — the
        // derived-ctor no-super ReferenceError factory.
        "ReferenceError" => 3,
        // RFC 20260720 刀 5b — the StringToBigInt parse-failure
        // SyntaxError factory.
        "SyntaxError" => 4,
        // §27.2.4.2 — the rejection an all-rejected `Promise.any`
        // answers. Its factory takes the `errors` array ahead of the
        // message, which is why torajs-throw reads this slot through
        // its own typed lookup.
        "AggregateError" => 5,
        // §19.2.6 — the URI kernels' malformed-input raise
        // (torajs-throw SLOT_URI_ERROR).
        "URIError" => 6,
        // §19.2.1.2 — registered beside the shared table, through its
        // own kernel (`EVAL_ERROR_REGISTER`)
        "EvalError" => -1,
        _ => return Some(Operand::ConstI64(0)),
    };
    let factory = format!("__new_{cname}");
    if let Some(fid) = ctx.fn_table.get(&factory).copied()
        && let Some(sig) = ctx.fn_sig_ids.get(&fid).copied()
    {
        let cur_block = ctx.cur_block;
        let fnaddr = ctx
            .f
            .append_inst(cur_block, InstKind::FnAddr(fid), Type::FnSig(sig), None);
        let call = if slot < 0 {
            InstKind::Call(
                ctx.fn_table
                    .kernel(EVAL_ERROR_REGISTER)
                    .expect("declared with its kernel")
                    .into(),
                vec![Operand::Value(fnaddr)],
            )
        } else {
            InstKind::call(
                ctx.intrinsics.register_native_error,
                vec![Operand::ConstI64(slot), Operand::Value(fnaddr)],
            )
        };
        ctx.f.append_void(cur_block, call);
    }
    Some(Operand::ConstI64(0))
}

/// torajs-throw — records the program's `__new_EvalError`. EvalError
/// stays out of the shared native-error table, so a program without
/// the class neither declares nor links this.
const EVAL_ERROR_REGISTER: &str = "__torajs_register_eval_error";

/// Declare [`EVAL_ERROR_REGISTER`] for a program that has an
/// `EvalError` factory to register.
pub(crate) fn declare_eval_error(
    module: &mut crate::ssa::Module,
    fn_table: &mut crate::ssa::FnTable,
    ast: &crate::ast::Ast,
) {
    let has_factory = (ast.stmts.iter())
        .any(|s| matches!(s, crate::ast::Stmt::FnDecl { name, .. } if name == "__new_EvalError"));
    if has_factory {
        let declare = crate::ssa_lower::declare_intrinsic;
        declare(
            module,
            fn_table,
            EVAL_ERROR_REGISTER,
            &[Type::Ptr],
            Type::Void,
        );
    }
}
