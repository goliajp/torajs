//! The exec-record lane: a `re.exec(s)` result, or a non-global
//! `s.match(re)` one, held as spans in a stack record instead of a
//! match array.
//!
//! The census (`ast::regex_exec_record`) lists the `let m = re.exec(s)`
//! declarations whose binding is only null-tested, read as `m.index`
//! / `m.input`, indexed by a constant, measured as `m[k].length`, or
//! re-assigned from the same regex. For those the declaration takes
//! this lane: `__torajs_regex_exec_span` writes group `k`'s UTF-16
//! start and end into slots `2k` / `2k + 1` of a record sized by the
//! largest index the program reads, and answers the hit flag, which is
//! what the binding's `I64` slot holds — 0 for a miss, so every null
//! test and truthiness consumer reads it the way the match-length
//! lane's (`ssa_lower_match_len`) is read. A hidden `Str` local beside
//! it keeps a share of the subject: `m[k]` is cut from it on demand
//! and `m.input` hands it back, and it dies with the scope like any
//! local.
//!
//! A read on a miss is the same catchable TypeError the array lane
//! raises for `null[0]`; `m[k].length` on a group that did not
//! participate is the one `undefined.length` raises. Both go through
//! the kernels the array lane's guards call, so the messages match.

use crate::ast::{Expr, ExprId};
use crate::ssa::{BlockId, InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;

mod read;
pub(crate) use read::{try_index, try_member, try_parse_int};

/// One binding's record: the span buffer, its size in group slots, and
/// the slot of the hidden local holding the subject.
#[derive(Clone, Copy)]
pub(crate) struct ExecRecord {
    pub(crate) buf: ValueId,
    pub(crate) n_slots: u32,
    pub(crate) subject_slot: ValueId,
}

/// A call that fills a record: `re.exec(subject)` or
/// `subject.match(re)`.
#[derive(Clone, Copy)]
struct RecordCall {
    callee: ExprId,
    re: ExprId,
    subject: ExprId,
    is_match: bool,
}

fn record_call(ctx: &LowerCtx<'_>, e: ExprId) -> Option<RecordCall> {
    let Expr::Call { callee, args } = ctx.ast.get_expr(e) else {
        return None;
    };
    let Expr::Member { obj, name } = ctx.ast.get_expr(*callee) else {
        return None;
    };
    let [arg] = args.as_slice() else {
        return None;
    };
    if matches!(ctx.ast.get_expr(*arg), Expr::Spread { .. }) {
        return None;
    }
    let (re, subject, is_match) = match name.as_str() {
        "exec" => (*obj, *arg, false),
        "match" => (*arg, *obj, true),
        _ => return None,
    };
    Some(RecordCall {
        callee: *callee,
        re,
        subject,
        is_match,
    })
}

/// The types the checker's `init_is_record` asked for, read back.
fn types_hold(ctx: &LowerCtx<'_>, c: RecordCall) -> bool {
    use crate::check::Type as T;
    let ty = |e: ExprId| ctx.expr_types.get(&e);
    ty(c.re) == Some(&T::RegExp)
        && (!c.is_match || (ty(c.callee) != Some(&T::Any) && ty(c.subject) == Some(&T::String)))
}

/// The record behind `e` when it names a binding held as one.
fn record_of(ctx: &LowerCtx<'_>, e: ExprId) -> Option<ExecRecord> {
    let Expr::Ident(n) = ctx.ast.get_expr(e) else {
        return None;
    };
    let local = ctx.locals.get(n)?;
    ctx.exec_records.get(&local.slot).copied()
}

/// `x[k]` over a record binding, with `k` inside the record.
fn record_index(ctx: &LowerCtx<'_>, e: ExprId) -> Option<(ExecRecord, ExprId, u32)> {
    let Expr::Index { obj, index } = ctx.ast.get_expr(e) else {
        return None;
    };
    let rec = record_of(ctx, *obj)?;
    let Expr::Number(n) = ctx.ast.get_expr(*index) else {
        return None;
    };
    if *n < 0.0 || n.fract() != 0.0 || *n >= f64::from(rec.n_slots) {
        return None;
    }
    Some((rec, *obj, *n as u32))
}

/// `let m = re.exec(s)` / `let m = s.match(re)` the census listed, on
/// the types the checker took it on: bind `m` to the hit flag of an
/// exec written into a fresh record.
pub(crate) fn try_lower_let(
    ctx: &mut LowerCtx<'_>,
    name: &str,
    type_ann: Option<&String>,
    init: ExprId,
) -> bool {
    if type_ann.is_some() {
        return false;
    }
    let Some(call) = record_call(ctx, init) else {
        return false;
    };
    let Some(&n_slots) = ctx.ast.regex_exec_record_callees.get(&call.callee) else {
        return false;
    };
    if !types_hold(ctx, call) {
        return false;
    }
    let cur_depth = ctx.scope_stack.len() - 1;
    let buf = ctx.f.append_inst(
        BlockId(0),
        InstKind::AllocaBytes(16 * u64::from(n_slots)),
        Type::Ptr,
        Some("__exec_span"),
    );
    // `@` keeps the hidden name out of the program's namespace
    let subject = format!("{name}@exec");
    crate::ssa_lower_stmt_let_decl_general::bind_let_slot(
        ctx,
        &subject,
        Type::Str,
        Operand::ConstPtrNull,
        false,
        false,
        cur_depth,
    );
    let subject_slot = ctx.locals[&subject].slot;
    let rec = ExecRecord {
        buf,
        n_slots,
        subject_slot,
    };
    let hit = emit_exec(ctx, rec, call);
    crate::ssa_lower_stmt_let_decl_general::bind_let_slot(
        ctx,
        name,
        Type::I64,
        hit,
        false,
        false,
        cur_depth,
    );
    let slot = ctx.locals[name].slot;
    ctx.exec_records.insert(slot, rec);
    // an element read off the binding may answer the `undefined`
    // sentinel, and its consumers (typeof, eq, `.length`) key on the
    // same registry the array lane fills
    ctx.nullable_arr_lets.insert(name.to_string());
    true
}

/// `m = re.exec(t)` / `m = t.match(re)` over a record binding: refill
/// the record and the hit flag. The assignment's value is the flag.
pub(crate) fn try_assign(ctx: &mut LowerCtx<'_>, name: &str, value: ExprId) -> Option<Operand> {
    let slot = ctx.locals.get(name)?.slot;
    let rec = *ctx.exec_records.get(&slot)?;
    let call = record_call(ctx, value)?;
    let hit = emit_exec(ctx, rec, call);
    ctx.f
        .append_void(ctx.cur_block, InstKind::Store(hit, Operand::Value(slot), 0));
    Some(hit)
}

/// Run the exec `call` makes into `rec` and answer the hit flag. The
/// record takes its own share of the subject, releasing the previous
/// one. A `match` evaluates its receiver, the subject, before its
/// argument; its regex is a literal or a top-level binding of one
/// (`ast::regex_exec_record`), read as a borrow like any other.
fn emit_exec(ctx: &mut LowerCtx<'_>, rec: ExecRecord, call: RecordCall) -> Operand {
    let lower_re = |ctx: &mut LowerCtx<'_>| {
        let re = ctx.lower_expr(call.re);
        assert_eq!(
            ctx.operand_ty(&re),
            Type::RegExp,
            "exec record regex lowered to a non-RegExp operand"
        );
        re
    };
    let lower_subject = crate::ssa_lower_call_regex_methods::lower_haystack;
    let (recv, (s, s_owned)) = if call.is_match {
        let subject = lower_subject(ctx, call.subject);
        (lower_re(ctx), subject)
    } else {
        let recv = lower_re(ctx);
        crate::ssa_lower_nullable_guard::emit_undefable_heap_guard(ctx, call.re, &recv);
        (recv, lower_subject(ctx, call.subject))
    };
    let hit = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.exec_record.regex_exec_span,
            vec![
                recv,
                s,
                Operand::Value(rec.buf),
                Operand::ConstI64(i64::from(rec.n_slots)),
            ],
        ),
        Type::I64,
        None,
    );
    // a frozen lastIndex under `g` / `y` is a recorded TypeError
    if s_owned {
        ctx.emit_throw_check_owned(None, s, Type::Str);
    } else {
        ctx.emit_throw_check(None);
        ctx.emit_rc_inc(s);
    }
    let old = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::Str, Operand::Value(rec.subject_slot), 0),
        Type::Str,
        None,
    );
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(s, Operand::Value(rec.subject_slot), 0),
    );
    ctx.emit_drop_value(Operand::Value(old), Type::Str);
    Operand::Value(hit)
}
