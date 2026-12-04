//! The classes behind a receiver's static class that run another body.
//!
//! The checker admits an instance of one class where another class's is
//! expected when it has every member (`Ast::class_crossings`), so a
//! receiver typed `N` may hold a `P`, whose `m` is `P`'s own. The direct
//! call to `N`'s body is right only for the classes that resolve `m` to
//! it; every other class a receiver may hold is told apart by its class
//! tag and calls its own body. A program with no crossing never reaches
//! past the first test here, so its calls stay one direct call.

use std::collections::BTreeMap;

use crate::ast::method_owner_is_in_chain as at_or_below;
use crate::check_assignable::class_crossing::held;
use crate::ssa::{Ask, CallGroup, FuncId, IPred, InstKind, Operand, Terminator, Type, ValueId};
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

/// The plan for `recv.method(…)` whose static class `cname` resolves
/// it to `fn_name` (`fid`); `None` when every class the receiver may
/// hold runs that body, or a call through the receiver's vtable slot
/// (`slotted`) reaches each instance's own body from its own row.
/// A class admitted from outside the hierarchy holds no row of `m`'s
/// type in that slot unless its body has the static one's signature.
pub(super) fn plan(
    ctx: &LowerCtx<'_>,
    slotted: bool,
    cname: &str,
    method: &str,
    (fn_name, fid): (&str, FuncId),
) -> Option<Plan> {
    if ctx.ast.class_crossings.is_empty() {
        return None;
    }
    let sig = |f: FuncId| {
        let (params, ret) = &ctx.fn_sigs[ctx.fn_sig_ids.get(&f)?.0 as usize];
        Some((params.get(1..).unwrap_or(&[]).to_vec(), *ret))
    };
    // a body's hidden argc / argv slots are integer and pointer
    // parameters another body's own parameters may happen to match:
    // bodies that hide different slots never take one call's arguments
    let tier = |f: &str| {
        let a = &ctx.ast;
        (a.this_first_argc_fns.get(f), a.this_first_argv_fns.get(f))
    };
    let own = (sig(fid), tier(fn_name));
    let parents = &ctx.ast.class_parents;
    let mut rows: BTreeMap<String, (FuncId, Vec<u32>)> = BTreeMap::new();
    for c in held(parents, &ctx.ast.class_crossings, cname) {
        let body = super::declaring_class_fn(ctx, &c, method);
        if body.as_deref() == Some(fn_name) {
            continue;
        }
        let row = body.and_then(|b| Some((ctx.fn_table.get(&b).copied()?, b)));
        let tag = ctx.class_name_to_tag.get(&c).copied();
        let (Some((f, b)), Some(tag)) = (row, tag) else {
            return Some(Plan::ByName);
        };
        let liskov = slotted && at_or_below(parents, cname, &c);
        if !liskov && (own.0.is_none() || (sig(f), tier(&b)) != own) {
            return Some(Plan::ByName);
        }
        rows.entry(b).or_insert((f, Vec::new())).1.push(tag);
    }
    if slotted || rows.is_empty() {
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
        lane_reaches(ctx.ast, method),
        "ssa-lower: a receiver of `{cname}` may hold instances whose `{method}` no typed call \
         reaches, and the any lane cannot reach `{method}` by name"
    );
    let ret_ty = ctx.f_ret_type_hint(fid);
    crate::ssa_lower_call_vtable_dispatch::by_name_emit(ctx, site, method, args, ret_ty)
}

/// A receiver of a class type the lowering holds in an any (a cast of
/// a map's value, `(m.get(k) as N).m()`) is no layout a typed call
/// reads: the call goes by name and finds the instance's own member,
/// whichever class it was made from. A name the lane cannot reach (a
/// private name) is re-parked for the next dispatcher.
pub(super) fn boxed(
    ctx: &mut LowerCtx<'_>,
    names: (&str, &str),
    site: (crate::ast::ExprId, Operand),
    args: &[crate::ast::ExprId],
    fid: FuncId,
) -> Option<Operand> {
    if !lane_reaches(ctx.ast, names.1) {
        ctx.redispatch_lowered = Some(site);
        return None;
    }
    Some(by_name(ctx, names, site, args, fid))
}

/// Whether the any lane can call `method` by name: [`by_name`]'s
/// precondition.
pub(super) fn lane_reaches(ast: &crate::ast::Ast, method: &str) -> bool {
    crate::ssa_lower_call_vtable_dispatch::by_name::by_name_member(ast, method) || spelled(method)
}

/// Whether the any lane finds the member `method` a call names under
/// that spelling, a `__` name the program wrote among them: every name
/// but a private name, a computed key and a symbol key, which run time
/// keys otherwise.
fn spelled(method: &str) -> bool {
    let keyed = ["__priv_", "__ccm_", "__sym_"]
        .iter()
        .any(|p| method.starts_with(p));
    !keyed && crate::ast::unmangle_key(method) == *method
}

/// The direct call of `fid` (`fn_name`) with `argv`, switched on the
/// class tag when the plan lists rows; answers the call's value and
/// the group of the calls.
pub(super) fn call(
    ctx: &mut LowerCtx<'_>,
    plan: Option<Plan>,
    (fn_name, fid): (&str, FuncId),
    (argv, own): (Vec<Operand>, Option<Own<'_>>),
    ret_ty: Type,
) -> (ValueId, CallGroup) {
    let Some(Plan::Rows(rows)) = plan else {
        let (v, group) = ctx.call_user(fid, argv, Some(ret_ty)).split();
        return (v, group.asking(vec![Ask::Name(fn_name.to_string())]));
    };
    let asks = std::iter::once(fn_name)
        .chain(rows.iter().map(|r| r.0.as_str()))
        .map(|n| Ask::Name(n.to_string()))
        .collect();
    // each row's body binds its own default where the call left one out
    let argvs: Vec<Vec<Operand>> = (rows.iter())
        .map(|(b, ..)| {
            let mut v = argv.clone();
            if let Some((o, user)) = own {
                o.fill(ctx, b, user, &mut v);
            }
            v
        })
        .collect();
    let (v, group) = emit_rows(ctx, &rows, fid, (argv, argvs), ret_ty);
    (v, group.asking(asks))
}

/// The positions a call leaves to each body's default, and where in its
/// argument list the user arguments start and which types they take.
pub(super) type Own<'a> = (&'a super::own_defaults::Fill, (usize, &'a [Type]));

/// The call of `fid` with `argv`, switched on the receiver's class tag
/// (`argv[0]`) to each row's body for the tags it lists, with the group
/// of every row's call.
pub(crate) fn emit_rows(
    ctx: &mut LowerCtx<'_>,
    rows: &[(String, FuncId, Vec<u32>)],
    fid: FuncId,
    (argv, argvs): (Vec<Operand>, Vec<Vec<Operand>>),
    ret_ty: Type,
) -> (ValueId, CallGroup) {
    let tag = crate::ssa_lower::load_obj_class_tag(ctx, argv[0]);
    let slot = (ret_ty != Type::Void).then(|| ctx.alloca_in_entry(ret_ty, Some("__cross_r")));
    let join = ctx.f.add_block();
    let mut groups = None;
    for ((_, f, tags), row_argv) in rows.iter().zip(argvs) {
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
        let (_, g) = call_into(ctx, *f, row_argv, ret_ty, (slot, join));
        groups = CallGroup::join(groups, Some(g));
        ctx.cur_block = rest;
    }
    let (v, g) = call_into(ctx, fid, argv, ret_ty, (slot, join));
    let group = CallGroup::join(groups, Some(g)).expect("the fallback call is one");
    ctx.cur_block = join;
    let v = match slot {
        Some(s) => ctx.f.append_inst(
            join,
            InstKind::Load(ret_ty, Operand::Value(s), 0),
            ret_ty,
            None,
        ),
        None => v,
    };
    (v, group)
}

/// Call `f`, keep its answer in `slot`, and go on at `join`.
fn call_into(
    ctx: &mut LowerCtx<'_>,
    f: FuncId,
    argv: Vec<Operand>,
    ret_ty: Type,
    (slot, join): (Option<ValueId>, crate::ssa::BlockId),
) -> (ValueId, CallGroup) {
    let cb = ctx.cur_block;
    let (v, group) = ctx.call_user(f, argv, Some(ret_ty)).split();
    if let Some(s) = slot {
        let store = InstKind::Store(Operand::Value(v), Operand::Value(s), 0);
        ctx.f.append_void(cb, store);
    }
    ctx.f.set_term(cb, Terminator::Br(join));
    (v, group)
}
