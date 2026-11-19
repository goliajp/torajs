//! A slot call on a receiver whose type is an ambiguous view
//! (`ssa_lower_pass_0_5::generic_views`): a `Box<any>` binding holding a
//! `Box<number>` instance wears that instance's row, whose `get` answers
//! a float where the call, emitted with `Box<any>`'s signature, reads a
//! boxed value. No signature fits both rows, so the call dispatches by
//! name through the any lane, which finds the body by the instance's own
//! class and boxes what it takes and answers.

use std::collections::HashSet;

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, SigId, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower::proofs::row_sig;
use crate::ssa_lower_checked_cast::CastSlot;

/// Whether the slot call of `method` on `recv`, emitted with the
/// signature `site`, takes this lane: the receiver is an ambiguous
/// view, and the rows it may hold, or the call itself, answer `method`
/// with more than one signature (a method whose signature does not
/// involve the instance's arguments stays one typed slot call). The
/// call's own signature counts because a view need not hold a row of
/// its own instance: a `Box<any>` binding holding only `Box<number>`
/// rows reaches them all with `Box<any>`'s signature.
///
/// The signatures are compared by SSA type past the receiver, not by
/// register: a boolean, a string and a boxed value all travel in a
/// general register, each encoded its own way.
///
/// Loud when the signatures differ but the member cannot go by name
/// ([`by_name_member`]), or the any lane would find a body other than
/// the one an instance runs: no typed call fits every row, so the
/// honest answer is to stop.
pub(crate) fn applies(ctx: &LowerCtx<'_>, recv: ExprId, method: &str, site: Option<SigId>) -> bool {
    if !ctx.ambiguous_recv(recv) {
        return false;
    }
    let ty = ctx.expr_types.get(&recv);
    let Some(view) = ty.and_then(crate::ssa_lower_pass_0_5::generic_views::class_ref) else {
        return false;
    };
    let sig = |r: &str| row_sig((ctx.ast, ctx.fn_table), r, method, |f| ctx.sig_of(f));
    let mut sigs: HashSet<Vec<Type>> = ctx.proofs.views().held_rows(view).filter_map(sig).collect();
    if let Some((params, ret)) = site.map(|s| &ctx.fn_sigs[s.0 as usize]) {
        sigs.insert(params.iter().skip(1).chain([ret]).copied().collect());
    }
    if sigs.len() <= 1 {
        return false;
    }
    let lost = (ctx.proofs.views().held_rows(view))
        .find(|r| table_body(ctx.ast, ctx.fn_table, r, method) == TableBody::Lost);
    if !by_name_member(ctx.ast, method) || lost.is_some() {
        panic!(
            "ssa-lower: a receiver of `{view}` may hold instances whose `{method}` take or \
             answer other types {sigs:?}, and the any lane cannot reach `{method}` by name{}",
            lost.map(|r| format!(" on `{r}`")).unwrap_or_default()
        );
    }
    true
}

/// The type call `eid` reads back when its receiver `recv` is typed
/// `any` and `method` can be found by name; `None` otherwise. Such a
/// receiver (`this` in a body cloned for an `any` receiver, or in a
/// value-inherited subclass `class C extends B` with `const B = A`)
/// may hold an object of no class, which has no method table to read,
/// so the call looks the method up on the object as the any lane does
/// (§13.3.6.1 EvaluateCall over the [[Get]] of `method`).
pub(crate) fn any_receiver(
    ctx: &LowerCtx<'_>,
    eid: ExprId,
    recv: ExprId,
    method: &str,
    base: Type,
) -> Option<Type> {
    let any = matches!(ctx.expr_types.get(&recv), Some(crate::check::Type::Any));
    if !any || !by_name_member(ctx.ast, method) {
        return None;
    }
    let target = ctx
        .call_retargets
        .get(&eid)
        .and_then(|t| ctx.fn_table.get(t));
    Some(target.map_or(base, |f| ctx.f_ret_type_hint(*f)))
}

/// The by-name call of `method` at `eid` (`args`, the receiver first),
/// its answer brought to `ret_ty`. The any lane counts what it is
/// handed: the arguments the source wrote, not the callee's padded
/// defaults, with a rest tail the call passes packed
/// (`Ast::rest_packed_sites`) read back as the arguments it packs. A
/// list holding a spread has a run-time count and takes the spread lane.
pub(crate) fn emit_call(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    args: &[ExprId],
    method: &str,
    ret_ty: Type,
) -> Operand {
    let ast = ctx.ast;
    let mut written = args[1..crate::ast::source_argc(ast, eid, args)].to_vec();
    if let (Some(&given), Some(&tail)) = (ast.rest_packed_sites.get(&eid), args.last()) {
        written = args.get(1..given.min(args.len())).unwrap_or(&[]).to_vec();
        match ast.get_expr(tail) {
            Expr::Array(elems) => written.extend(elems),
            // `Array.from(src)` stands for `...src`, the empty array's helper for nothing
            _ if ast.rest_packed_from.contains(&tail) => written.push(tail),
            _ => {}
        }
    }
    let spread = |e: &ExprId| {
        matches!(ast.get_expr(*e), Expr::Spread { .. }) || ast.rest_packed_from.contains(e)
    };
    if written.iter().any(spread) {
        let v = crate::ssa_lower_call_spread::lower_method_spread(ctx, args[0], method, &written);
        return match v {
            Operand::Value(v) => answer(ctx, v, ret_ty),
            other => other,
        };
    }
    let recv = ctx.lower_expr(args[0]);
    emit(ctx, (args[0], recv), method, &written, ret_ty)
}

/// How a value of this type is passed: in a float register, in a
/// general register, or not at all.
pub(crate) fn abi_class(t: &Type) -> char {
    match t {
        Type::F64 => 'f',
        Type::Void => 'v',
        _ => 'w',
    }
}

/// What the any lane's method table for the class row `row` answers
/// for `m`, as far as the program can tell.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TableBody {
    /// A body that reads the instance it is handed by name: a generic
    /// class's receiver-polymorphic twin
    /// (`retarget_generic_class_methods`), or a plain class's own.
    Own,
    /// One of the generic class `D`'s typed bodies for `m`, inherited
    /// by a plain class (`A extends Box<number>`).
    Inherited,
    /// Nothing, or a body other than the one the instance runs: a
    /// generic declarer that minted no twin leaves the table the
    /// parent's row.
    Lost,
}

/// [`TableBody`] of the class row `row` for `m`.
pub(crate) fn table_body(
    ast: &crate::ast::Ast,
    fn_table: &crate::ssa::FnTable,
    row: &str,
    m: &str,
) -> TableBody {
    let generic = row.contains("$$");
    let mut c = row.split_once("$$").map_or(row, |(b, _)| b);
    for _ in 0..=ast.class_parents.len() {
        let decl = format!("__cm_{c}__{m}");
        let plain = (ast.class_type_params.get(c)).is_none_or(Vec::is_empty);
        if let Some(twin) = ast.cmany_twins.get(&decl).filter(|_| generic || !plain) {
            if generic {
                let minted = fn_table.contains_key(&format!("{twin}$$anywv"));
                return if minted {
                    TableBody::Own
                } else {
                    TableBody::Lost
                };
            }
            return TableBody::Inherited;
        }
        if plain && fn_table.contains_key(&decl) {
            return TableBody::Own;
        }
        if (ast.method_owners.get(m)).is_some_and(|o| o.iter().any(|x| x == c)) {
            return TableBody::Lost;
        }
        let Some(Some(p)) = ast.class_parents.get(c) else {
            return TableBody::Lost;
        };
        c = p;
    }
    TableBody::Lost
}

/// Whether a call of the slot member `m` through an ambiguous view
/// goes by name: the one judgment every lane reaching a slot through a
/// view and the slot ABI check (`assert_vtable_slot_abi`) share, so the
/// check never takes on trust a lane that stays typed. An accessor face
/// (`<key>_get` / `<key>_set`) is read and written through its own lanes,
/// which keep the typed slot call.
pub(crate) fn by_name_member(ast: &crate::ast::Ast, m: &str) -> bool {
    let face = ast.accessor_slots.contains(m);
    let key = (m.strip_suffix("_get").or_else(|| m.strip_suffix("_set"))).filter(|_| face);
    dispatchable(key.unwrap_or(m))
}

/// Whether the any lane looks the method `method` up as written: not
/// a lowering-internal `__` name, nor a mangled computed key
/// (`[Symbol.iterator]`).
pub(crate) fn dispatchable(method: &str) -> bool {
    !method.starts_with("__") && crate::ast::unmangle_key(method) == *method
}

/// `recv_op` (the lowered `recv`) `.method(args…)` through the any lane,
/// its answer brought to `ret_ty`, the type the call site reads.
pub(crate) fn emit(
    ctx: &mut LowerCtx<'_>,
    (recv, recv_op): (ExprId, Operand),
    method: &str,
    args: &[ExprId],
    ret_ty: Type,
) -> Operand {
    let boxed = ctx.box_to_any(recv_op);
    let tok = ctx.park_owned_temp(recv, &boxed);
    let v = crate::ssa_lower_any_method_call::emit_any_method_call(
        ctx,
        boxed,
        method,
        Operand::ConstPtrNull,
        args,
    );
    ctx.unpark_owned_temp(tok);
    ctx.release_owned_temp(recv, &boxed);
    ctx.emit_throw_check_owned(None, Operand::Value(v), Type::Any);
    answer(ctx, v, ret_ty)
}

/// An accessor read's owned `any` answer `v` (the any lane's [[Get]]
/// of `key`) as a value of `ret_ty`, the getter's return type: the same
/// checked crossing as a by-name call's ([`answer`]). A heap type has
/// no checked crossing here, its layout not being one the view can
/// vouch for, so it stops the build rather than unbox unchecked bits.
pub(crate) fn view_answer(ctx: &mut LowerCtx<'_>, v: ValueId, ret_ty: Type, key: &str) -> Operand {
    match ret_ty {
        Type::F64 | Type::I64 | Type::Bool | Type::Str | Type::Any => answer(ctx, v, ret_ty),
        _ => panic!(
            "ssa-lower: the getter `{key}` read through a generic view answers {ret_ty:?}, \
             which no checked cast brings back from the any lane"
        ),
    }
}

/// A by-name call's owned `any` answer `v` as a value of `ret_ty`, the
/// type the typed side reads. A number, boolean or string crosses only
/// as one: the instance the receiver holds may answer another type
/// (a `Box<number>` view holding a `Box<any>`), and an annotated slot
/// takes only a value already of its type, anything else a TypeError
/// (`ssa_lower_checked_cast`). Other types cross as the boxed call
/// answers them.
pub(crate) fn answer(ctx: &mut LowerCtx<'_>, v: ValueId, ret_ty: Type) -> Operand {
    let (kernel, ty, shown) = match ret_ty {
        Type::F64 | Type::I64 => (ctx.intrinsics.anyv_cast_number, Type::F64, "number"),
        Type::Bool => (ctx.intrinsics.anyv_cast_bool, Type::Bool, "boolean"),
        Type::Str => (ctx.intrinsics.anyv_cast_str, Type::Str, "string"),
        _ => return crate::ssa_lower_call_closure_local::coerce_any_result(ctx, v, ret_ty),
    };
    crate::boundary_census::note_ty("K13", ctx.f.name.as_str(), None, ret_ty);
    let got = Operand::Value(v);
    let tok = ctx.push_throw_temp(got, Type::Any);
    let line = crate::ssa_lower_checked_cast::site_line(CastSlot::Return, shown);
    let site = Operand::Value(ctx.intern_string_literal(line.as_str()));
    let call = InstKind::Call(kernel, vec![got, site]);
    let out = Operand::Value(ctx.f.append_inst(ctx.cur_block, call, ty, None));
    ctx.emit_throw_check(None);
    ctx.pop_throw_temp(tok);
    ctx.emit_drop_value(got, Type::Any);
    match ret_ty {
        Type::I64 => ctx.coerce_to_i64(out),
        _ => out,
    }
}
