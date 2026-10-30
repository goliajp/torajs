//! A slot call on a receiver whose type is an ambiguous view
//! (`ssa_lower_pass_0_5::generic_views`): a `Box<any>` binding holding a
//! `Box<number>` instance wears that instance's row, whose `get` answers
//! a float where the call, emitted with `Box<any>`'s signature, reads a
//! boxed value. No signature fits both rows, so the call dispatches by
//! name through the any lane, which finds the body by the instance's own
//! class and boxes what it takes and answers.

use std::collections::{HashMap, HashSet};

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_checked_cast::CastSlot;
use crate::ssa_lower_module_metadata_vtables::row_body;

/// Whether the call of `method` on `recv` takes this lane: the
/// receiver is an ambiguous view, the rows it may hold answer `method`
/// with more than one signature (a method whose signature does not
/// involve the instance's arguments stays one typed slot call), and the
/// method's name is one the any lane can look up ([`dispatchable`]).
///
/// The signatures are compared by SSA type past the receiver, not by
/// register: a boolean, a string and a boxed value all travel in a
/// general register, each encoded its own way.
pub(crate) fn applies(ctx: &LowerCtx<'_>, recv: ExprId, method: &str) -> bool {
    if !ctx.ambiguous_recv(recv) || !dispatchable(method) {
        return false;
    }
    let ty = ctx.expr_types.get(&recv);
    let Some(view) = ty.and_then(crate::ssa_lower_pass_0_5::generic_views::class_ref) else {
        return false;
    };
    let body = |r: &str| row_body(ctx.ast, ctx.fn_table, r, method);
    let sigs: HashSet<Vec<Type>> = (ctx.proofs.views().held_rows(view))
        .filter_map(body)
        .filter_map(|f| {
            let (params, ret) = &ctx.fn_sigs[ctx.fn_sig_ids.get(&f)?.0 as usize];
            Some(params.iter().skip(1).chain([ret]).copied().collect())
        })
        .collect();
    sigs.len() > 1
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
    fn_table: &HashMap<String, crate::ssa::FuncId>,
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
