//! `process.{platform|argv|env}` + `Bun.argv` + `process.env.NAME`
//! Member-access cluster pulled out of
//! [`crate::ssa_lower::lower_expr_inner`]'s `Expr::Member` god-arm as
//! chunk-57 of the decomp. First non-`Expr::Call` god-arm chunk —
//! this sibling owns four atomic Member-shape lowerings, each a
//! self-contained intrinsic Call or constant operand.
//!
//! - **v0.3 #3** — `process.platform` → `__torajs_process_platform()`
//!   `Type::Str` (other `process.*` are calls and route through
//!   `resolve_callee`).
//! - **v0.3 #3.c** — `process.argv` / `Bun.argv` →
//!   `__torajs_process_argv()` building an `Array<Str>` (element type
//!   interned through the same `arr_layouts` path other Array
//!   builders use).
//! - **v0.3 #3** — `process.env.<NAME>` → `__torajs_process_getenv`
//!   with the property name interned as a `Str` literal; the receiver
//!   `process.env` is never lowered.
//! - `process.env`, `process.stdout`, `process.stderr` and
//!   `process.stdin` have no value of their own: they are lowered only
//!   as the receiver of the shapes above and of the `write` / `read`
//!   calls, `typeof` answers them statically ([`typeof_member`]), and
//!   any other read of one is rejected at compile time rather than
//!   standing in a value that reads wrong.
//!
//! Returns `Some(op)` on hit; `None` on miss. Sibling tries each
//! arm in source order and falls through the chain.

use crate::ast::{Expr, ExprId};
use crate::modules::load_builtin::is_process;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::{LowerCtx, intern_arr_layout};

pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, obj: ExprId, name: &str) -> Option<Operand> {
    let obj_expr = ctx.ast.get_expr(obj);
    if let Expr::Ident(n) = obj_expr {
        let n = n.as_str();
        if is_process(n) && name == "platform" {
            let cur_block = ctx.cur_block;
            let v = ctx.f.append_inst(
                cur_block,
                InstKind::Call(ctx.intrinsics.process_platform, Vec::new()),
                Type::Str,
                None,
            );
            return Some(Operand::Value(v));
        }
        if (is_process(n) || n == "Bun") && name == "argv" {
            let arr_id = intern_arr_layout(ctx.arr_layouts, Type::Str);
            let cur_block = ctx.cur_block;
            let v = ctx.f.append_inst(
                cur_block,
                InstKind::Call(ctx.intrinsics.process_argv, Vec::new()),
                Type::Arr(arr_id),
                None,
            );
            return Some(Operand::Value(v));
        }
        if n == "performance" && name == "timeOrigin" {
            let f = ctx.fn_table[crate::ssa_lower_intrinsics_date::perf::TIME_ORIGIN];
            let cur_block = ctx.cur_block;
            let v = ctx
                .f
                .append_inst(cur_block, InstKind::Call(f, Vec::new()), Type::F64, None);
            return Some(Operand::Value(v));
        }
        if is_process(n) && valueless_member(name) {
            panic!(
                "ssa-lower: `process.{name}` as a value is not supported yet; \
                 only `process.env.NAME`, `process.stdout.write(s)`, \
                 `process.stderr.write(s)` and `process.stdin.read()` are"
            );
        }
    }
    if let Expr::Member {
        obj: inner_obj,
        name: inner_name,
    } = obj_expr
        && inner_name == "env"
        && let Expr::Ident(n) = ctx.ast.get_expr(*inner_obj)
        && is_process(n)
    {
        let key_str = ctx.intern_string_literal(name);
        let cur_block = ctx.cur_block;
        let v = ctx.f.append_inst(
            cur_block,
            InstKind::Call(ctx.intrinsics.process_getenv, vec![Operand::Value(key_str)]),
            Type::Str,
            None,
        );
        return Some(Operand::Value(v));
    }
    None
}

/// The members of `process` that exist only as the receiver of a
/// shape the lowering knows.
fn valueless_member(name: &str) -> bool {
    matches!(name, "env" | "stdout" | "stderr" | "stdin")
}

/// `typeof process.<member>` for a member with no value of its own.
pub(crate) fn typeof_member(ctx: &LowerCtx<'_>, expr: ExprId) -> Option<&'static str> {
    let Expr::Member { obj, name } = ctx.ast.get_expr(expr) else {
        return None;
    };
    let on_process = matches!(ctx.ast.get_expr(*obj), Expr::Ident(n) if is_process(n));
    (on_process && valueless_member(name)).then_some("object")
}
