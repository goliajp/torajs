//! Bun runtime cluster (`Bun.file` / `Bun.gc` / `fetch` /
//! `<response>.text()` / `<bunfile>.text() / .exists()` /
//! `__torajs_weakref_create`) pulled out of
//! [`crate::ssa_lower::lower_expr_inner`] `Expr::Call` dispatch as
//! chunk-21 of the `Expr::Call` god-arm decomp (chunks 1-20 = Arr
//! higher-order + Map dispatch + Set dispatch + Arr.push + Number
//! instance methods + bare-name globals + Str regex methods + Number
//! namespace + Array.from + Arr predicate iter + Arr.flatMap +
//! Object.entries + fn-indirect + Number/String/Boolean coercion +
//! universal methods + closure-local + Object.values + Object.keys +
//! Object.getPrototypeOf + Object.assign).
//!
//! Six small arms share a common shape: identify a Bun-flavoured call
//! site (either by global namespace `Bun.<m>`, the bare `fetch` /
//! `__torajs_weakref_create` globals, or by static type / syntactic
//! receiver shape) and emit the corresponding intrinsic call. Each
//! returns `Some(op)` on hit, `None` on miss so the caller falls
//! through to the next arm or generic Call lowering.
//!
//! Semantics summary (per tr's bun-parity slice):
//! - `Bun.file(path)` — SSA-level no-op passthrough; the BunFile
//!   handle is the path Str. Method dispatch on the handle
//!   (`.text()` / `.exists()`) uses the path directly.
//! - `Bun.gc(synchronous)` — fires the Bacon-Rajan cycle collector
//!   (`cycle_collect`). The bool arg is ignored (JSC gates concurrent
//!   GC; tr runs the collector synchronously).
//! - `fetch(url)` the injection left free — synchronous wire of
//!   `__torajs_fetch_response`, which
//!   returns the Promise itself: fulfilled with a heap Response*, or
//!   rejected with a TypeError when no response came back.
//! - `<response>.text()` — typed on `Type::Object("Response")`:
//!   `__torajs_response_text`, which reads the body once.
//! - `<bunfile>.text() / .exists()` — receiver shape `Bun.file(...)`.
//!   `.text()` routes through `fs_read_file_sync`, `.exists()` through
//!   `fs_exists_sync` (bool → i64 coerced before primitive-Promise wrap).
//! - `__torajs_weakref_create(target)` — observation only, target NOT
//!   consumed. The registry observes the ptr; the user's binding
//!   continues normal drop semantics so the surrounding scope's drop
//!   walk fires `weakref_target_dying`.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    match ctx.ast.get_expr(callee) {
        Expr::Ident(n) => {
            if n == "fetch" {
                // checker mirror (`check_type_of_call_global_ctors`): a
                // binding of the program's own, or a written global
                // property, is called as the value the name holds
                if crate::ssa_lower_ident_global::user_binds(ctx, n)
                    || ctx.scans.proto_shadow.writes_global(n)
                {
                    return None;
                }
                return lower_fetch(ctx, args);
            }
            if n == "__torajs_weakref_create" {
                return try_lower_weakref_create(ctx, args);
            }
            None
        }
        Expr::Member { obj, name } => {
            let recv_id = *obj;
            let m_name = name.clone();
            // Bun.<method>(...)
            if let Expr::Ident(ns) = ctx.ast.get_expr(recv_id)
                && ns == "Bun"
            {
                if m_name == "file" {
                    return try_lower_bun_file(ctx, args);
                }
                if m_name == "gc" {
                    return try_lower_bun_cycle_collect(ctx, args);
                }
            }
            // <response>.text() — typed Response receiver.
            if m_name == "text"
                && args.is_empty()
                && let Some(op) = try_lower_response_text(ctx, recv_id)
            {
                return Some(op);
            }
            // <bunfile>.text() / .exists() / .json() — syntactic receiver shape.
            if matches!(m_name.as_str(), "text" | "exists" | "json") && args.is_empty() {
                return try_lower_bunfile_method(ctx, recv_id, &m_name);
            }
            None
        }
        _ => None,
    }
}

/// `Bun.file(path)` — pass the path Str straight through. Caller's
/// `arg_op` is the BunFile handle. Identity pass-through: the result
/// IS the arg value under the owned-result invariant, so a borrow-
/// shaped path shares (+1, source keeps its stake — the old consume
/// stole it, String(str)-station twin); owned temps transfer.
fn try_lower_bun_file(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    if args.len() != 1 {
        return None;
    }
    let arg_op = ctx.lower_expr(args[0]);
    if !ctx.expr_transfers_ownership(args[0]) {
        ctx.emit_rc_inc(arg_op);
    }
    Some(arg_op)
}

/// `Bun.gc(synchronous)` — fire the Bacon-Rajan cycle collector. The
/// bool arg is lowered for side-effect parity but ignored at the
/// intrinsic level (tr is always synchronous).
fn try_lower_bun_cycle_collect(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    for a in args.iter() {
        let _ = ctx.lower_expr(*a);
    }
    let cur_block = ctx.cur_block;
    let cycle_collect = ctx.intrinsics.cycle_collect;
    ctx.f
        .append_void(cur_block, InstKind::call(cycle_collect, vec![]));
    Some(Operand::ConstI64(0))
}

/// `fetch(url)` the injection left free — `__torajs_fetch_response`,
/// which
/// answers the Promise: fulfilled with a heap `Response*`, or rejected
/// when no response came back.
pub(crate) fn lower_fetch(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    if args.len() != 1 {
        return None;
    }
    let url_op = ctx.lower_expr(args[0]);
    let cur_block = ctx.cur_block;
    let kernel = ctx
        .fn_table
        .kernel(crate::ssa_lower_call_class_synth::fetch::CELL_KERNEL)
        .expect("declared with its kernel");
    let p_v = ctx.f.append_inst(
        cur_block,
        InstKind::call(kernel, vec![url_op]),
        Type::Promise,
        None,
    );
    // the kernel borrows the url (reads into a CString), so an Ident
    // arg keeps its stake and its scope drop; owned temps release here.
    ctx.release_owned_temp(args[0], &url_op);
    Some(Operand::Value(p_v))
}

/// `<response>.text()` on the native Response cell:
/// `__torajs_response_text`, which marks the body used and answers its
/// promise, or one rejected when it was used already. Returns `None` if
/// the receiver is not typed Response so a sibling arm (BunFile) can
/// claim the call.
fn try_lower_response_text(ctx: &mut LowerCtx<'_>, resp_id: ExprId) -> Option<Operand> {
    if !matches!(
        ctx.expr_types.get(&resp_id),
        Some(crate::check::Type::Object("Response"))
    ) {
        return None;
    }
    let resp_op = ctx.lower_expr(resp_id);
    let cur_block = ctx.cur_block;
    let text = ctx
        .fn_table
        .kernel(crate::ssa_lower_call_class_synth::fetch::TEXT_KERNEL)
        .expect("declared with its kernel");
    let p_v = ctx.f.append_inst(
        cur_block,
        InstKind::call(text, vec![resp_op]),
        Type::Promise,
        None,
    );
    // the kernel borrows the cell
    if crate::ssa_lower_member_web_runtime::owned_receiver(ctx, resp_id, &resp_op) {
        ctx.emit_drop_value(resp_op, Type::Response);
    }
    Some(Operand::Value(p_v))
}

/// `<bunfile>.text() / .exists() / .json()` — receiver expression-tree
/// shape must be `Bun.file(...)` so we don't intercept user methods of
/// those names on other objects. `.text()` reads via
/// `fs_read_file_sync`, `.exists()` via `fs_exists_sync`, `.json()`
/// parses the text read on the any lane, then each wraps its value in
/// a fulfilled Promise.
/// MVP "synchronous-then-resolve"; real I/O suspension lands with the
/// state-machine async/await trunk.
fn try_lower_bunfile_method(
    ctx: &mut LowerCtx<'_>,
    file_id: ExprId,
    m_name: &str,
) -> Option<Operand> {
    let is_bun_file = matches!(
        ctx.ast.get_expr(file_id),
        Expr::Call { callee: f_callee, .. }
            if matches!(
                ctx.ast.get_expr(*f_callee),
                Expr::Member { obj: ns_id, name: m }
                    if m == "file"
                        && matches!(
                            ctx.ast.get_expr(*ns_id),
                            Expr::Ident(ns) if ns == "Bun"
                        )
            )
    );
    if !is_bun_file {
        return None;
    }
    let path_op = ctx.lower_expr(file_id);
    let cur_block = ctx.cur_block;
    let promise_alloc_fulfilled_heap = ctx.intrinsics.promise_alloc_fulfilled_heap;
    let promise_alloc_fulfilled = ctx.intrinsics.promise_alloc_fulfilled;
    if m_name == "text" {
        let fs_read_file_sync = ctx.intrinsics.fs_read_file_sync;
        let str_v = ctx.f.append_inst(
            cur_block,
            InstKind::call(fs_read_file_sync, vec![path_op]),
            Type::Str,
            None,
        );
        let p_v = ctx.f.append_inst(
            cur_block,
            InstKind::call(promise_alloc_fulfilled_heap, vec![Operand::Value(str_v)]),
            Type::Promise,
            None,
        );
        return Some(Operand::Value(p_v));
    }
    if m_name == "json" {
        return Some(lower_bunfile_json(ctx, path_op));
    }
    // m_name == "exists": Bool result → coerce to i64 → primitive Promise.
    let fs_exists_sync = ctx.intrinsics.fs_exists_sync;
    let bool_v = ctx.f.append_inst(
        cur_block,
        InstKind::call(fs_exists_sync, vec![path_op]),
        Type::Bool,
        None,
    );
    let arg_i64 = ctx.coerce_bool_to_i64(Operand::Value(bool_v));
    let cur_block = ctx.cur_block;
    let p_v = ctx.f.append_inst(
        cur_block,
        InstKind::call(promise_alloc_fulfilled, vec![arg_i64]),
        Type::Promise,
        None,
    );
    Some(Operand::Value(p_v))
}

/// `Bun.file(p).json()`: the whole text parses into a value of any
/// kind, which the promise holds as it is (an annotated binding of the
/// awaited value converts nothing, `check_stmt_let_decl::any_layout_slot`).
/// A text that does not parse throws its SyntaxError here, before the
/// promise exists.
fn lower_bunfile_json(ctx: &mut LowerCtx<'_>, path_op: Operand) -> Operand {
    let text = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(ctx.intrinsics.fs_read_file_sync, vec![path_op]),
        Type::Str,
        None,
    );
    let text_any = ctx.box_to_any(Operand::Value(text));
    let parsed = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(ctx.intrinsics.json_parse_any, vec![text_any]),
        Type::Any,
        None,
    );
    ctx.emit_drop_value(Operand::Value(text), Type::Str);
    ctx.emit_throw_check(None);
    let repr = crate::ssa_lower_promise_repr_mark::REPR_ANY;
    ctx.emit_promise_alloc_fulfilled_repr(Operand::Value(parsed), true, repr)
}

/// `__torajs_weakref_create(target)` — observation only. The target is
/// NOT consumed: the registry observes the ptr without keeping it
/// alive, and the binding the user wrote (`new WeakRef(b)` with `b`
/// aliased) keeps normal drop semantics. The generic Call path would
/// mark the arg consumed and skip the surrounding scope's drop walk,
/// so we intercept here.
fn try_lower_weakref_create(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    if args.len() != 1 {
        return None;
    }
    let target_op = ctx.lower_expr(args[0]);
    let cur_block = ctx.cur_block;
    let weakref_create = ctx.intrinsics.weakref_create;
    let v = ctx.f.append_inst(
        cur_block,
        InstKind::call(weakref_create, vec![target_op]),
        Type::WeakRef,
        None,
    );
    Some(Operand::Value(v))
}
