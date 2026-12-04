//! A by-name method call the checker retargeted to an any-widen clone
//! (`check_type_of_call::any_widen::member`) whose receiver may hold an
//! instance that runs another body: an override below the receiver's
//! class, or a class admitted into it.
//!
//! An argument of each widened parameter's kind at run time takes the
//! typed call the lane emits anyway (the vtable slot, or the class-tag
//! switch over the typed bodies), so typed callers and typed arguments
//! pay nothing new. Any other argument goes to the clone of the body
//! the instance runs, picked by its class tag among the bodies the
//! receiver may hold, the clone the call was retargeted to as the
//! default arm. A heap-typed widened parameter has no inline test, and
//! its call always takes the clones.
//!
//! The default arm is right only when every instance the receiver may
//! hold wears a tag the rows list or one that runs the retargeted body.
//! A receiver whose class the lowering cannot name, or one of a program
//! that admits an `any` (or an object) into a class type, may hold an
//! instance of any class, and a call that would take rows goes by name.

use crate::ast::ExprId;
use crate::check_assignable::class_crossing::slot_bodies;
use crate::ssa::{CallGroup, FuncId, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_terminal::any_split;

/// How a call retargeted to an any-widen clone `__cm_<C>__<m>$$anyw…`
/// reaches the bodies its receiver may run.
pub(crate) enum Wide {
    /// Every class the receiver may hold runs the one body: the call
    /// goes to its clone as a direct call.
    One(FuncId),
    /// Each other body's clone, with the class tags that run it.
    Rows(Rows),
    /// Some body has no clone of the retarget's signature, or some
    /// class no tag: the call goes by name through the any lane, which
    /// binds the arguments as passed and finds the instance's own body.
    ByName(FuncId),
}

pub(crate) struct Rows {
    /// The clone the call was retargeted to.
    pub(crate) head: FuncId,
    head_name: String,
    rows: Vec<(String, FuncId, Vec<u32>)>,
}

impl Rows {
    /// What the prediction is asked about the clones the call may run,
    /// until the calls are settled.
    pub(crate) fn asks(&self) -> Vec<crate::ssa::Ask> {
        (std::iter::once(&self.head_name).chain(self.rows.iter().map(|r| &r.0)))
            .map(|n| crate::ssa::Ask::Name(n.clone()))
            .collect()
    }
}

impl Wide {
    pub(crate) fn into_rows(self) -> Option<Rows> {
        match self {
            Wide::Rows(r) => Some(r),
            _ => None,
        }
    }

    /// The clone the call was retargeted to.
    pub(crate) fn head(&self) -> FuncId {
        match self {
            Wide::One(f) | Wide::ByName(f) => *f,
            Wide::Rows(r) => r.head,
        }
    }
}

/// The most tag compares a call's rows take before the call goes by name
/// instead: each compare adds a block and a direct call with the whole
/// argument list at the site, and past eight of them the chain is
/// longer than the by-name call it stands in for (a boxed receiver, an
/// argument buffer and one runtime call), with the average instance
/// paying four or more compares before its body.
const MAX_TAGS: usize = 8;

/// The plan of call `eid` of `method` on `recv`, when the checker
/// retargeted it to an any-widen clone of a class method.
pub(crate) fn plan(ctx: &LowerCtx<'_>, eid: ExprId, recv: ExprId, method: &str) -> Option<Wide> {
    let target = ctx.call_retargets.get(&eid)?;
    let (base, rest) = target.rsplit_once("$$anyw")?;
    if !base.starts_with("__cm_") {
        return None;
    }
    let head = *ctx.fn_table.get(target)?;
    let ast = ctx.ast;
    let Some(cname) = crate::ssa_lower_member_obj_field::class_name_of_expr(ctx, recv) else {
        return Some(Wide::ByName(head));
    };
    let Some(bodies) = slot_bodies(ast, &ast.class_crossings, &cname, method) else {
        return Some(Wide::ByName(head));
    };
    // an open class type may hold an instance of a class no body lists,
    // even when every listed body is the retarget's own
    if ast.class_open {
        return Some(Wide::ByName(head));
    }
    if bodies.keys().all(|b| b == base) {
        return Some(Wide::One(head));
    }
    // past the receiver, whose type is each body's own class
    let face = |f: FuncId, name: &str| {
        let sig = (ctx.fn_sig_ids.get(&f)).map(|s| &ctx.fn_sigs[s.0 as usize]);
        let sig = sig.map(|(params, ret)| (params.get(1..).unwrap_or(&[]), ret));
        let tier = (
            ast.this_first_argc_fns.get(name),
            ast.this_first_argv_fns.get(name),
        );
        (sig, tier)
    };
    let own = face(head, target);
    let mut rows = Vec::new();
    for (b, classes) in bodies.into_iter().filter(|(b, _)| b != base) {
        let clone = format!("{b}$$anyw{rest}");
        let tags: Option<Vec<u32>> = (classes.iter())
            .map(|c| ctx.class_name_to_tag.get(c).copied())
            .collect();
        let (Some(&f), Some(tags)) = (ctx.fn_table.get(&clone), tags) else {
            return Some(Wide::ByName(head));
        };
        if face(f, &clone) != own {
            return Some(Wide::ByName(head));
        }
        rows.push((clone, f, tags));
    }
    if rows.iter().map(|r| r.2.len()).sum::<usize>() > MAX_TAGS {
        return Some(Wide::ByName(head));
    }
    let head_name = target.clone();
    Some(Wide::Rows(Rows {
        head,
        head_name,
        rows,
    }))
}

/// The call of `w` with `argv` (aligned to the clones' signature, the
/// receiver first), `typed` emitting the lane's typed call.
pub(crate) fn emit(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    w: &Rows,
    argv: Vec<Operand>,
    typed: impl FnOnce(&mut LowerCtx<'_>, Vec<Operand>) -> (Operand, Option<CallGroup>),
) -> (Operand, Option<CallGroup>) {
    let wide = |ctx: &mut LowerCtx<'_>, argv: Vec<Operand>| {
        let ret_ty = ctx.f_ret_type_hint(w.head);
        let argvs = vec![argv.clone(); w.rows.len()];
        let (v, group) = crate::ssa_lower_call_sibling_class_dispatch::crossing::emit_rows(
            ctx,
            &w.rows,
            w.head,
            (argv, argvs),
            ret_ty,
        );
        let v = match ret_ty {
            Type::Void => Operand::ConstPtrNull,
            _ => Operand::Value(v),
        };
        (v, Some(group))
    };
    match any_split::split_slots(ctx, eid, w.head, argv.len()) {
        Some(split) => any_split::emit_with(ctx, &split, w.head, &argv, (typed, wide)),
        None => wide(ctx, argv),
    }
}
