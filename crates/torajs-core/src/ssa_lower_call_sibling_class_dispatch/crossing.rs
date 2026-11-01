//! The classes behind a receiver's static class that run another body.
//!
//! The checker admits an instance of one class where another class's is
//! expected when it has every member (`Ast::class_crossings`), so a
//! receiver typed `N` may hold a `P`, whose `m` is `P`'s own. The direct
//! call to `N`'s body is right only for the classes that resolve `m` to
//! it; every other class a receiver may hold is told apart by its class
//! tag and calls its own body. A program with no crossing never reaches
//! past the first test here, so its calls stay one direct call.

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::method_owner_is_in_chain as at_or_below;
use crate::ssa::{FuncId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// How a call of `m` through a receiver of static class `N` reaches the
/// bodies of the other classes its receiver may hold.
pub(super) enum Plan {
    /// Every such body takes and answers what `N`'s does: the call
    /// switches on the class tag, each body with the tags it runs for.
    Rows(Vec<(String, FuncId, Vec<u32>)>),
    /// Some body takes or answers other types, or the class reads `m`
    /// from somewhere other than a body (a field, Object.prototype): no
    /// typed call fits every class, so the call goes by name through the
    /// any lane, which finds the member on the instance's own class.
    ByName,
}

/// Every class whose instances a receiver of static class `cname` may
/// hold: its own and its descendants, and, for each crossing into one
/// of those, the source class's own — transitively.
fn held(ast: &crate::ast::Ast, cname: &str) -> BTreeSet<String> {
    let parents = &ast.class_parents;
    let mut held = BTreeSet::new();
    let mut work = vec![cname.to_string()];
    while let Some(x) = work.pop() {
        if !held.insert(x.clone()) {
            continue;
        }
        let below = parents.keys().filter(|c| at_or_below(parents, &x, c));
        work.extend(below.cloned());
        for (to, from) in &ast.class_crossings {
            if at_or_below(parents, &x, to) {
                work.extend(from.iter().cloned());
            }
        }
    }
    held
}

/// The plan for `recv.method(…)` whose static class `cname` resolves
/// it to `fn_name` (`fid`); `None` when every class the receiver may
/// hold runs that body.
/// A call through the receiver's vtable slot (`slotted`) already reads
/// each instance's own row.
pub(super) fn plan(
    ctx: &LowerCtx<'_>,
    slotted: bool,
    cname: &str,
    method: &str,
    (fn_name, fid): (&str, FuncId),
) -> Option<Plan> {
    if slotted || ctx.ast.class_crossings.is_empty() {
        return None;
    }
    let sig = |f: FuncId| {
        let (params, ret) = &ctx.fn_sigs[ctx.fn_sig_ids.get(&f)?.0 as usize];
        Some((params.get(1..).unwrap_or(&[]).to_vec(), *ret))
    };
    let own_sig = sig(fid);
    let mut rows: BTreeMap<String, (FuncId, Vec<u32>)> = BTreeMap::new();
    for c in held(ctx.ast, cname) {
        let body = super::declaring_class_fn(ctx, &c, method);
        if body.as_deref() == Some(fn_name) {
            continue;
        }
        let row = body.and_then(|b| Some((ctx.fn_table.get(&b).copied()?, b)));
        let tag = ctx.class_name_to_tag.get(&c).copied();
        let (Some((f, b)), Some(tag)) = (row, tag) else {
            return Some(Plan::ByName);
        };
        if own_sig.is_none() || sig(f) != own_sig {
            return Some(Plan::ByName);
        }
        rows.entry(b).or_insert((f, Vec::new())).1.push(tag);
    }
    if rows.is_empty() {
        return None;
    }
    let rows = rows.into_iter().map(|(b, (f, tags))| (b, f, tags));
    Some(Plan::Rows(rows.collect()))
}

/// [`Plan::ByName`]: `recv.method(args…)` through the any lane, its
/// answer brought to the type `fid` (the static class's body) answers.
pub(super) fn by_name(
    ctx: &mut LowerCtx<'_>,
    (cname, method): (&str, &str),
    site: (crate::ast::ExprId, Operand),
    args: &[crate::ast::ExprId],
    fid: FuncId,
) -> Operand {
    assert!(
        crate::ssa_lower_call_vtable_dispatch::by_name::by_name_member(ctx.ast, method),
        "ssa-lower: a receiver of `{cname}` may hold instances whose `{method}` no typed call \
         reaches, and the any lane cannot reach `{method}` by name"
    );
    let ret_ty = ctx.f_ret_type_hint(fid);
    crate::ssa_lower_call_vtable_dispatch::by_name_emit(ctx, site, method, args, ret_ty)
}

/// The direct call of `fid` (`fn_name`) with `argv`, switched on the
/// class tag when the plan lists rows; answers the call's value and
/// whether a body it may reach can throw.
pub(super) fn call(
    ctx: &mut LowerCtx<'_>,
    plan: Option<Plan>,
    (fn_name, fid): (&str, FuncId),
    argv: Vec<Operand>,
    ret_ty: Type,
) -> (ValueId, bool) {
    let Some(Plan::Rows(rows)) = plan else {
        let v = ctx
            .f
            .append_inst(ctx.cur_block, InstKind::Call(fid, argv), ret_ty, None);
        return (v, ctx.may_throw_fns.contains(fn_name));
    };
    let throws = std::iter::once(fn_name)
        .chain(rows.iter().map(|r| r.0.as_str()))
        .any(|f| ctx.may_throw_fns.contains(f));
    (emit_rows(ctx, &rows, fid, argv, ret_ty), throws)
}

/// The call of `fid` with `argv`, switched on the receiver's class tag
/// (`argv[0]`) to each row's body for the tags it lists.
fn emit_rows(
    ctx: &mut LowerCtx<'_>,
    rows: &[(String, FuncId, Vec<u32>)],
    fid: FuncId,
    argv: Vec<Operand>,
    ret_ty: Type,
) -> ValueId {
    let tag = crate::ssa_lower::load_obj_class_tag(ctx, argv[0]);
    let slot = (ret_ty != Type::Void).then(|| ctx.alloca_in_entry(ret_ty, Some("__cross_r")));
    let join = ctx.f.add_block();
    for (_, f, tags) in rows {
        let hit = ctx.f.add_block();
        for t in tags {
            let next = ctx.f.add_block();
            let eq = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::ICmp(IPred::Eq, Operand::Value(tag), Operand::ConstI64(*t as i64)),
                Type::Bool,
                None,
            );
            let cb = ctx.cur_block;
            let term = Terminator::CondBr {
                cond: Operand::Value(eq),
                then_blk: hit,
                else_blk: next,
            };
            ctx.f.set_term(cb, term);
            ctx.cur_block = next;
        }
        let rest = ctx.cur_block;
        ctx.cur_block = hit;
        call_into(ctx, *f, argv.clone(), ret_ty, (slot, join));
        ctx.cur_block = rest;
    }
    let v = call_into(ctx, fid, argv, ret_ty, (slot, join));
    ctx.cur_block = join;
    match slot {
        Some(s) => ctx.f.append_inst(
            join,
            InstKind::Load(ret_ty, Operand::Value(s), 0),
            ret_ty,
            None,
        ),
        None => v,
    }
}

/// Call `f`, keep its answer in `slot`, and go on at `join`.
fn call_into(
    ctx: &mut LowerCtx<'_>,
    f: FuncId,
    argv: Vec<Operand>,
    ret_ty: Type,
    (slot, join): (Option<ValueId>, crate::ssa::BlockId),
) -> ValueId {
    let cb = ctx.cur_block;
    let v = ctx.f.append_inst(cb, InstKind::Call(f, argv), ret_ty, None);
    if let Some(s) = slot {
        let store = InstKind::Store(Operand::Value(v), Operand::Value(s), 0);
        ctx.f.append_void(cb, store);
    }
    ctx.f.set_term(cb, Terminator::Br(join));
    v
}
