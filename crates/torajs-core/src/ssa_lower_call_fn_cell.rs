//! The pointer-to-closure direction of the argument contract
//! ([`crate::ssa_lower_call_arg_conv::ArgConv::FnSigToClosure`]): a
//! function value a call hands a closure parameter as a bare pointer
//! becomes the closure cell that stands for it.

use crate::ast::{Expr, ExprId, Stmt};
use crate::ssa::{BlockId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use std::collections::HashSet;

mod alias;
pub(crate) mod dynamic;

use crate::ast::forwarders_let_init_axis::const_alias_init;
use alias::{ALIAS, frame_body};

/// The closure cell for a function value the call hands a closure
/// parameter as a bare pointer (+1, released by the calling lane after
/// the call). A top-level function's value is the canonical cell of
/// its forwarder shell, which every value read of the function
/// answers; the collector mints the shell for a function named in a
/// member call's argument. A choice among such functions
/// (`c ? f1 : f2`, `f1 || f2`) picks the cell of the function the
/// pointer is; any other pointer finds its cell by the address at run
/// time.
pub(crate) fn fn_value_cell(
    ctx: &mut LowerCtx<'_>,
    expected: Type,
    arg: ExprId,
    op: Operand,
) -> Operand {
    static_fn_value_cell(ctx, expected, arg, op).unwrap_or_else(|| {
        crate::ssa_lower_call_fn_cell::dynamic::dynamic_fn_value_cell(ctx, Some(expected), op)
    })
}

/// [`fn_value_cell`] for a lane that holds only the operand: the
/// expression the operand was lowered from stands for the argument
/// when it is a static choice of functions, and any other pointer finds
/// its cell by the address at run time.
pub(crate) fn operand_fn_value_cell(
    ctx: &mut LowerCtx<'_>,
    expected: Type,
    op: Operand,
) -> Operand {
    let origin = match op {
        Operand::Value(v) => (ctx.f.blocks.iter())
            .flat_map(|b| &b.insts)
            .find(|i| i.result == Some(v))
            .and_then(|i| i.origin),
        _ => None,
    };
    origin
        .and_then(|e| static_fn_value_cell(ctx, expected, e, op))
        .unwrap_or_else(|| {
            crate::ssa_lower_call_fn_cell::dynamic::dynamic_fn_value_cell(ctx, Some(expected), op)
        })
}

/// The fn object (+1) of the function `op`, lowered from the static
/// choice of functions `e`, points at, typed as the first leaf's
/// closure. None when `e` is not such a choice.
pub(crate) fn fn_choice_owned_cell(
    ctx: &mut LowerCtx<'_>,
    e: ExprId,
    op: Operand,
) -> Option<Operand> {
    let mut leaves: Vec<(String, String)> = Vec::new();
    // a factory whose every return recurses names no leaf
    if !static_fn_leaves(ctx, e, &mut leaves) || leaves.is_empty() {
        return None;
    }
    let expected = crate::ssa_lower_closure::closure_value_ty(ctx, &leaves[0].1);
    static_fn_value_cell(ctx, expected, e, op)
}

/// The bare function `op`, lowered from `e` when it has a source,
/// boxed into `any` as its fn object, borrowed: the one function a
/// `const` alias names is its canonical cell, and any other pointer
/// finds its cell by the address at run time. The nullish values of
/// an `F | undefined` slot box as the `null` and `undefined` they are.
pub(crate) fn box_fn_value(ctx: &mut LowerCtx<'_>, e: Option<ExprId>, op: Operand) -> Operand {
    let mut leaves: Vec<(String, String)> = Vec::new();
    if let Some(e) = e
        && static_fn_leaves(ctx, e, &mut leaves)
        && let [(_, shell)] = leaves.as_slice()
        && let Some(&fid) = ctx.fn_table.get(shell.as_str())
    {
        let shell = shell.clone();
        let ty = crate::ssa_lower_closure::closure_value_ty(ctx, &shell);
        let cell = crate::ssa_lower_closure_canonical::canonical_cell(ctx, &shell, fid, ty);
        return ctx.box_to_any(cell);
    }
    let cell = dynamic::dynamic_fn_value_cell_borrowed(ctx, None, op);
    ctx.box_heap_slot_or_undef(cell)
}

/// The `(tag, value)` pair an `any` slot stores for the bare function
/// `op` lowered from `e`, as [`box_fn_value`] boxes it. `owned` gives
/// the pair a stake of its own, for a slot the runtime does not share
/// into.
pub(crate) fn fn_value_slot_pair(
    ctx: &mut LowerCtx<'_>,
    e: ExprId,
    op: Operand,
    owned: bool,
) -> (Operand, Operand) {
    let boxed = box_fn_value(ctx, Some(e), op);
    ctx.pack_any_slot_value(&boxed, crate::ssa::Type::Any, owned)
}

/// Is `e` a static choice of top-level functions with forwarder
/// shells, the arm a join turns into its canonical cell?
pub(crate) fn is_static_fn_choice(ctx: &LowerCtx<'_>, e: ExprId) -> bool {
    let mut leaves: Vec<(String, String)> = Vec::new();
    static_fn_leaves(ctx, e, &mut leaves) && !leaves.is_empty()
}

/// [`fn_value_cell`] answering None, instead of refusing, when `arg`
/// is not a static choice of top-level functions.
pub(crate) fn static_fn_value_cell(
    ctx: &mut LowerCtx<'_>,
    expected: Type,
    arg: ExprId,
    op: Operand,
) -> Option<Operand> {
    let mut leaves: Vec<(String, String)> = Vec::new();
    if !static_fn_leaves(ctx, arg, &mut leaves) {
        return None;
    }
    let ((_, last), rest) = leaves.split_last()?;
    let kind = if rest.is_empty() { "K1" } else { "K2" };
    crate::ast_closure_param_tag::fn_repr::today::conv(ctx, kind, Some(arg));
    if rest.is_empty() {
        return Some(crate::ssa_lower_closure::lower(
            ctx,
            last.clone(),
            Vec::new(),
        ));
    }
    let slot = ctx.alloca_in_entry(expected, Some("__fncell"));
    let after = ctx.f.add_block();
    let sig = ctx.operand_ty(&op);
    for (f, shell) in rest {
        let fid = ctx.fn_table[f.as_str()];
        let addr = ctx
            .f
            .append_inst(ctx.cur_block, InstKind::FnAddr(fid), sig, None);
        let eq = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::ICmp(IPred::Eq, op, Operand::Value(addr)),
            Type::Bool,
            None,
        );
        let hit = ctx.f.add_block();
        let next = ctx.f.add_block();
        let cond = Operand::Value(eq);
        ctx.f.set_term(
            ctx.cur_block,
            Terminator::CondBr {
                cond,
                then_blk: hit,
                else_blk: next,
            },
        );
        ctx.cur_block = hit;
        store_cell(ctx, shell.clone(), slot, after);
        ctx.cur_block = next;
    }
    store_cell(ctx, last.clone(), slot, after);
    ctx.cur_block = after;
    let load = InstKind::Load(expected, Operand::Value(slot), 0);
    Some(Operand::Value(ctx.f.append_inst(
        ctx.cur_block,
        load,
        expected,
        None,
    )))
}

fn store_cell(ctx: &mut LowerCtx<'_>, shell: String, slot: ValueId, after: BlockId) {
    let cell = crate::ssa_lower_closure::lower(ctx, shell, Vec::new());
    let store = InstKind::Store(cell, Operand::Value(slot), 0);
    ctx.f.append_void(ctx.cur_block, store);
    ctx.f.set_term(ctx.cur_block, Terminator::Br(after));
}

/// Collect `(function, forwarder shell)` for every value `e` may
/// answer, through the operators that hand an operand straight
/// through and through a direct call of a top-level function whose
/// every return is such a value. False when one of them is not a
/// top-level function with a shell.
fn static_fn_leaves(ctx: &LowerCtx<'_>, e: ExprId, out: &mut Vec<(String, String)>) -> bool {
    leaves_in(ctx, e, None, &mut Vec::new(), out)
}

/// [`static_fn_leaves`] with the names bound in the function `e` sits
/// in: `None` for the function being lowered, else the params and
/// body bindings of the callee `stack` last entered.
fn leaves_in(
    ctx: &LowerCtx<'_>,
    e: ExprId,
    frame: Option<&HashSet<String>>,
    stack: &mut Vec<String>,
    out: &mut Vec<(String, String)>,
) -> bool {
    let bound = |n: &str| frame.map_or(ctx.locals.contains_key(n), |f| f.contains(n));
    match ctx.ast.get_expr(ctx.peel_as_wrappers(e)) {
        Expr::Ident(f) if !bound(f) && ctx.fn_table.contains_key(f) => {
            let shell = crate::ast::shell_names(f)
                .into_iter()
                .find(|n| ctx.fn_table.contains_key(n.as_str()));
            let Some(shell) = shell else {
                return false;
            };
            if !out.iter().any(|(g, _)| g == f) {
                out.push((f.clone(), shell));
            }
            true
        }
        // a `const` of the frame aliasing such a choice holds the same
        // pointer (`const fp: F = inc; c ? fp : g`)
        Expr::Ident(n) if bound(n) => {
            let key = format!("{ALIAS}{n}");
            let Some(init) = (!stack.contains(&key))
                .then(|| const_alias_init(frame_body(ctx, stack)?, n))
                .flatten()
            else {
                return false;
            };
            stack.push(key);
            let ok = leaves_in(ctx, init, frame, stack, out);
            stack.pop();
            ok
        }
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => {
            leaves_in(ctx, *then_branch, frame, stack, out)
                && leaves_in(ctx, *else_branch, frame, stack, out)
        }
        Expr::Nullish { lhs: a, rhs: b }
        | Expr::BinOp {
            op: crate::ast::BinOp::LAnd | crate::ast::BinOp::LOr,
            left: a,
            right: b,
        } => leaves_in(ctx, *a, frame, stack, out) && leaves_in(ctx, *b, frame, stack, out),
        Expr::Sequence { right, .. } => leaves_in(ctx, *right, frame, stack, out),
        Expr::Call { callee, .. } => match ctx.ast.get_expr(ctx.peel_as_wrappers(*callee)) {
            Expr::Ident(g) if !bound(g) => callee_leaves(ctx, g, stack, out),
            _ => false,
        },
        _ => false,
    }
}

/// The leaves of every value the top-level function `g` returns. A
/// call already being followed (recursion) adds nothing of its own.
fn callee_leaves(
    ctx: &LowerCtx<'_>,
    g: &str,
    stack: &mut Vec<String>,
    out: &mut Vec<(String, String)>,
) -> bool {
    if stack.iter().any(|s| s == g) {
        return true;
    }
    let decl = crate::ast::toplevel_stmts_flat(ctx.ast)
        .into_iter()
        .find_map(|s| match s {
            Stmt::FnDecl {
                name, params, body, ..
            } if name == g && params.first().is_none_or(|p| p.name != "__env") => {
                Some((params, body))
            }
            _ => None,
        });
    let Some((params, body)) = decl else {
        return false;
    };
    let rets = crate::ast_collect_fn_closure_target::fn_returns(body);
    if rets.is_empty() {
        return false;
    }
    let mut frame: HashSet<String> = params.iter().map(|p| p.name.clone()).collect();
    crate::ast_collect_bindings::collect_local_binding_names(body, &mut frame);
    stack.push(g.to_string());
    let ok = rets
        .iter()
        .all(|r| leaves_in(ctx, *r, Some(&frame), stack, out));
    stack.pop();
    ok
}
