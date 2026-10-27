//! The owned entry of a function a strict tail call reaches through a
//! value its caller's frame holds (§15.10.3 PrepareForTailCall).
//!
//! A tail-position any call hands its callee over borrowed when the
//! callee's holder outlives the frame (`ssa_lower_tail_call`). A
//! callee the frame holds itself — a call's result, as in
//! `return getF()(n - 1)` — can only be kept alive by a reference the
//! site keeps, and every body borrows its closure, so before this the
//! site released that reference after the call and kept its frame.
//!
//! The owned entry is a second copy of the function whose closure env
//! is owned: the body is lowered again with the env bound as an owned
//! local, so every exit of the copy releases it, and a tail call of
//! the copy releases it with the other locals before it leaves. Its
//! adapter is the function's boxed adapter calling the copy. A site
//! whose callee the frame holds asks the resolver for the owned entry
//! of the function it sits in: a callee that is a plain closure of
//! that function enters the copy and the site's reference goes with
//! it; any other callee takes the shim that releases it after the
//! call, as before.
//!
//! Only functions whose own body holds such a site get the copy
//! (B-4: the shape is a `return` whose call's callee is itself a
//! call), and only when the copy can be entered the way the adapter
//! is: a closure body with a straight-line adapter, no argv face, a
//! synchronous `any`-returning strict body. Mutual recursion through
//! such callees reaches a function other than the one the site is in
//! and keeps the shim.

use std::cell::Cell;
use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::ssa::{self, FuncId, InstKind, Module, Operand, Terminator, Type};

/// The owned entries of a module, by the lifted closure they copy.
#[derive(Default)]
pub(crate) struct TailOwn {
    entries: HashMap<String, OwnEntry>,
    /// The body being lowered is an owned copy.
    lowering: Cell<bool>,
}

/// One function's owned copy and its adapter.
#[derive(Clone, Copy)]
pub(crate) struct OwnEntry {
    pub(crate) body: FuncId,
    pub(crate) entry: FuncId,
}

impl TailOwn {
    pub(crate) fn of(&self, name: &str) -> Option<OwnEntry> {
        self.entries.get(name).copied()
    }

    /// Whether the body being lowered is an owned copy, whose env the
    /// frame releases.
    pub(crate) fn lowering_copy(&self) -> bool {
        self.lowering.get()
    }

    pub(crate) fn set_lowering_copy(&self, on: bool) {
        self.lowering.set(on);
    }
}

/// The name of the owned copy of `name`.
pub(crate) fn copy_name(name: &str) -> String {
    format!("{}{name}", ssa::TAIL_COPY_PREFIX)
}

/// Declare the owned copy and adapter of every closure that needs one
/// (module doc). The copy is an empty shell until Pass 2B lowers it.
pub(crate) fn declare(
    ast: &Ast,
    closure_decls: &[(usize, FuncId)],
    module: &mut Module,
    fn_table: &mut HashMap<String, FuncId>,
    fn_sig_ids: &mut HashMap<FuncId, ssa::SigId>,
    boxed_entries: &HashMap<FuncId, (FuncId, ssa::SigId)>,
) -> TailOwn {
    let mut own = TailOwn::default();
    for &(stmt_idx, fid) in closure_decls {
        let Stmt::FnDecl { name, body, .. } = &ast.stmts[stmt_idx] else {
            continue;
        };
        if module.funcs[fid.0 as usize].ret != Type::Any
            || ast.body_is_sloppy(body)
            || ast.async_ssa.fns.contains(name)
            || ast.fn_async_value_fns.contains(name)
            || ast.gen_env_methods.contains_key(name)
            || !body.iter().any(|s| has_held_callee_return(ast, s))
        {
            continue;
        }
        let Some(&(adapter, adapter_sig)) = boxed_entries.get(&fid) else {
            continue;
        };
        let copy_fid = FuncId(module.funcs.len() as u32);
        let entry_fid = FuncId(copy_fid.0 + 1);
        let Some(entry) = retarget_adapter(module, adapter, fid, copy_fid) else {
            continue;
        };
        let copy = copy_name(name);
        let shell = ssa::Function::new(&copy, Type::Any);
        module.funcs.push(shell);
        module.funcs.push(entry);
        fn_table.insert(copy, copy_fid);
        fn_table.insert(module.funcs[entry_fid.0 as usize].name.clone(), entry_fid);
        if let Some(&sig) = fn_sig_ids.get(&fid) {
            fn_sig_ids.insert(copy_fid, sig);
        }
        fn_sig_ids.insert(entry_fid, adapter_sig);
        own.entries.insert(
            name.clone(),
            OwnEntry {
                body: copy_fid,
                entry: entry_fid,
            },
        );
    }
    own
}

/// The adapter of `body` calling `copy` instead, when it is one block
/// that loads its arguments, calls `body` once and returns: an exit
/// that skipped the call would leave the env reference unreleased,
/// and a body reading the argv itself would read it after the next
/// tail call overwrote it.
fn retarget_adapter(
    module: &Module,
    adapter: FuncId,
    body: FuncId,
    copy: FuncId,
) -> Option<ssa::Function> {
    let mut f = module.funcs[adapter.0 as usize].clone();
    let [block] = f.blocks.as_mut_slice() else {
        return None;
    };
    if !matches!(block.term, Terminator::Ret(_)) {
        return None;
    }
    let env = *f.params.first()?;
    let mut calls = 0;
    for inst in &mut block.insts {
        match &mut inst.kind {
            InstKind::Call(callee, args) if *callee == body => {
                let argv_face = args.iter().any(|a| {
                    matches!(a, Operand::Value(v) if *v != env && f.values[v.0 as usize].ty == Type::Ptr)
                });
                if argv_face {
                    return None;
                }
                *callee = copy;
                calls += 1;
            }
            InstKind::Call(callee, _)
                if module.funcs[callee.0 as usize]
                    .name
                    .starts_with("__torajs_") => {}
            InstKind::Call(..)
            | InstKind::CallIndirect(..)
            | InstKind::FnAddr(_)
            | InstKind::BoxedEntryAddr(_) => return None,
            _ => {}
        }
    }
    if calls != 1 {
        return None;
    }
    f.name = format!(
        "{}entry_{}",
        ssa::TAIL_COPY_PREFIX,
        module.funcs[body.0 as usize].name
    );
    Some(f)
}

/// Whether `s` holds a `return` whose call, in a tail position of the
/// return expression, calls the result of a call.
fn has_held_callee_return(ast: &Ast, s: &Stmt) -> bool {
    let any = |b: &[Stmt]| b.iter().any(|s| has_held_callee_return(ast, s));
    match s {
        Stmt::Return(Some(e)) => tail_calls_held(ast, *e),
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            has_held_callee_return(ast, then_branch)
                || else_branch
                    .as_deref()
                    .is_some_and(|e| has_held_callee_return(ast, e))
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }
        | Stmt::Labeled { body, .. } => has_held_callee_return(ast, body),
        Stmt::Block(b) | Stmt::Multi(b) => any(b),
        Stmt::Switch { cases, default, .. } => {
            cases.iter().any(|c| any(&c.body)) || default.as_deref().is_some_and(any)
        }
        _ => false,
    }
}

fn tail_calls_held(ast: &Ast, e: ExprId) -> bool {
    let e = crate::ssa_lower_return_borrow::peel_passthrough(ast, e);
    match ast.get_expr(e) {
        Expr::Call { callee, .. } => {
            let callee = crate::ssa_lower_return_borrow::peel_passthrough(ast, *callee);
            matches!(ast.get_expr(callee), Expr::Call { .. })
        }
        _ => false,
    }
}

/// Name the lowered owned copy of `name`. Its env parameter is renamed
/// too: the self-tail rewrite keys on `__env`, and looping the copy
/// would release its env once per round on a reference taken once.
pub(crate) fn name_copy(f: &mut ssa::Function, name: &str) {
    f.name = copy_name(name);
    if let Some(&env) = f.params.first() {
        f.values[env.0 as usize].name = Some(OWNED_ENV.into());
    }
}

/// In an owned copy, bind the env as an owned local of the root
/// scope: every exit releases it with the frame's other locals, a tail
/// call before it leaves.
pub(crate) fn bind_owned_env(ctx: &mut crate::ssa_lower::LowerCtx<'_>, name: &str) {
    if !ctx.scans.tail_own.lowering_copy() {
        return;
    }
    let Some(env) = ctx.locals.get("__env").map(|i| i.slot) else {
        return;
    };
    let ty = crate::ssa_lower_closure::closure_value_ty(ctx, name);
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(ty, Operand::Value(env), 0),
        ty,
        None,
    );
    let local = ctx.alloca(ty, Some(OWNED_ENV));
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::Value(v), Operand::Value(local), 0),
    );
    ctx.locals.insert(
        OWNED_ENV.into(),
        crate::ssa_lower::LocalInfo {
            slot: local,
            ty,
            moved: false,
            borrowed: false,
            boxed: false,
            scope_depth: 0,
        },
    );
    ctx.scope_stack[0].push(OWNED_ENV.into());
}

const OWNED_ENV: &str = "__env_owned";
