//! `declare_intrinsic` + `synthesize_main` extracted from `ssa_lower.rs`
//! chunk 367.
//!
//! - `declare_intrinsic` — helper used at intrinsic-table registration
//!   sites (and by `ssa_lower_substr_trim_into::declare_all`).
//! - `synthesize_main` — top-level driver that constructs a `LowerCtx`
//!   over the program's top-level stmts, primes escape-capture / deque /
//!   escape-obj sets, walks each top-level stmt, and drains microtasks +
//!   cycle-collector before returning. A module that awaits at its top
//!   level is lowered as a body function instead, and `main` is a
//!   wrapper that calls it and then drains and exits the same way
//!   (`ssa_lower_fn::async_main`).

use std::collections::HashMap;

use crate::ast::Stmt;
use crate::ast::unit_marks::UnitSpec;
use crate::ssa::{self, FuncId, InstKind, Module, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_fn::async_main::{BODY_NAME, ModuleCalls, emit_body_call};
use main_ctx::{MainEnv, MainTarget};

pub(crate) mod main_ctx;
pub(crate) mod unit_entries;

pub(crate) fn declare_intrinsic(
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    name: &'static str,
    param_tys: &[Type],
    ret_ty: Type,
) -> FuncId {
    // a build declares about a thousand of these, and nothing reads a
    // declaration's parameters by name: none is given one
    let mut f = ssa::Function::new(ssa::FnName::from_static(name), ret_ty);
    for &t in param_tys {
        f.add_unnamed_param(t);
    }
    // No blocks → declaration only; backend supplies the body.
    let id = FuncId(module.funcs.len() as u32);
    fn_table.insert(name, id);
    module.funcs.push(f);
    id
}

/// The top level as `main`, or, given the id the module body will
/// have, as that body plus the wrapper `main` around it. Answers the
/// function lowered from the statements, the wrapper, and the strings
/// both interned (numbered from `string_id_base`), and the holds of the
/// function lowered from the statements when it stays as lowered.
/// `frame_result_reprs` is that of the module's `ModuleScans`, `outer`,
/// which takes over its `receiver_rerouted` and learns of its releases.
pub(crate) fn synthesize_main(
    stmts: &[&Stmt],
    mut env: MainEnv<'_>,
    string_id_base: usize,
    body: Option<FuncId>,
    (frame_result_reprs, outer): (
        HashMap<FuncId, i64>,
        &crate::ssa_lower_ctx_state::ModuleScans,
    ),
) -> (
    ssa::Function,
    Option<ssa::Function>,
    Vec<ssa::StringLiteral>,
    Vec<ssa::CallHold>,
) {
    let unit = env.ast.units.unit.as_ref();
    let mut f = top_level_fn(body, unit);
    let entry = f.add_block();
    let mut new_strings: Vec<ssa::StringLiteral> = Vec::new();
    let scans = main_scans(&env, frame_result_reprs, outer);
    let holds = {
        let target = MainTarget {
            f: &mut f,
            entry,
            new_strings: &mut new_strings,
            string_id_base,
            suspend_body: body.is_some(),
        };
        let mut ctx = env.ctx(target, &scans);
        lower_top_level(&mut ctx, stmts);
        if ctx.cur_open() {
            if body.is_some() || unit.is_some() {
                // the wrapper (the program) drains and exits once the
                // body (the init) is done
                crate::ssa_lower_teardown::emit_local_drops(&mut ctx);
                let cb = ctx.cur_block;
                ctx.f.set_term(cb, Terminator::Ret(None));
            } else {
                drain_and_exit(&mut ctx, None);
            }
        }
        std::mem::take(&mut ctx.temps.holds)
    };
    let wrapper = body.map(|body| {
        let base = string_id_base + new_strings.len();
        let (wrapper, strings) = lower_wrapper(&mut env, &scans, body, base);
        new_strings.extend(strings);
        wrapper
    });
    outer
        .closure_releases
        .set(outer.closure_releases.get() | scans.closure_releases.get());
    (outer.tag_gates).set(outer.tag_gates.get() + scans.tag_gates.get());
    outer.shell_notes.absorb(&scans.shell_notes);
    // the module body becomes a frame's state machine: its blocks are
    // rewritten, so it keeps every hold
    let holds = if wrapper.is_some() { Vec::new() } else { holds };
    (f, wrapper, new_strings, holds)
}

/// The top level's `ModuleScans`: fresh over the AST, with the
/// module's `frame_result_reprs` and what `outer` already holds of
/// rerouted receivers and written exec.
fn main_scans(
    env: &MainEnv<'_>,
    frame_result_reprs: HashMap<FuncId, i64>,
    outer: &crate::ssa_lower_ctx_state::ModuleScans,
) -> crate::ssa_lower_ctx_state::ModuleScans {
    let mut scans = crate::ssa_lower_ctx_state::ModuleScans::of(env.ast, env.expr_types);
    scans.frame_result_reprs = frame_result_reprs;
    scans.receiver_rerouted = outer.receiver_rerouted.clone();
    scans.proto_shadow.carry_exec_written(&outer.proto_shadow);
    scans.process_end = (env.fn_table.get(crate::modules::load_builtin::PROCESS_END)).copied();
    scans
}

/// The function the top level lowers into: the module body when it
/// awaits, a unit's init, or `main`. The program that links a unit
/// calls its init, then drains and exits itself.
fn top_level_fn(body: Option<FuncId>, unit: Option<&UnitSpec>) -> ssa::Function {
    assert!(
        unit.is_none() || body.is_none(),
        "a unit's top level cannot await"
    );
    match (body, unit) {
        (Some(_), _) => ssa::Function::new(BODY_NAME, Type::Void),
        (None, Some(unit)) => ssa::Function::new(unit.init_name(), Type::Void),
        (None, None) => ssa::Function::new("main", Type::I32),
    }
}

/// The wrapper `main` that calls the module body, then drains and exits.
fn lower_wrapper(
    env: &mut MainEnv<'_>,
    scans: &crate::ssa_lower_ctx_state::ModuleScans,
    body: FuncId,
    string_id_base: usize,
) -> (ssa::Function, Vec<ssa::StringLiteral>) {
    let mut wrapper = ssa::Function::new("main", Type::I32);
    let entry = wrapper.add_block();
    let mut strings: Vec<ssa::StringLiteral> = Vec::new();
    {
        let target = MainTarget {
            f: &mut wrapper,
            entry,
            new_strings: &mut strings,
            string_id_base,
            suspend_body: false,
        };
        let mut ctx = env.ctx(target, scans);
        emit_body_call(&mut ctx, body);
        let exit_code = ModuleCalls::of(&ctx).exit_code;
        drain_and_exit(&mut ctx, Some(exit_code));
    }
    (wrapper, strings)
}

/// Prime the binding sets and lower each top-level statement, up to
/// the first that closes the block.
fn lower_top_level(ctx: &mut LowerCtx<'_>, stmts: &[&Stmt]) {
    crate::undef_f64_fields::prime(ctx);
    // T-15.g.5 — prime the binding sets BEFORE lowering any
    // top-level let-decl (an unprimed escape-captured `let`
    // stack-allocs and SIGABRTs at env_drop; see the helper doc).
    let _ = ctx.prime_body_binding_sets(stmts.iter().copied());
    crate::ssa_lower::alias_hazard::prime(ctx, stmts.iter().copied());
    crate::ssa_lower_stmt_let_decl_recursive::hoist_forward_boxes(ctx, stmts.iter().copied());
    crate::ssa_lower_toplevel_globals::var_seed::seed_slots(ctx);
    let mut prev: Option<&Stmt> = None;
    for s in stmts {
        if !ctx.try_lower_while_fast(prev, s) {
            ctx.lower_top_stmt(s);
        }
        // Terminating statement (top-level throw in particular)
        // closed the block — stop lowering siblings, same as the
        // Block / Multi / try-body / switch-case walks. Without
        // this guard dead siblings append into the terminated
        // block and execute before its terminator.
        if !ctx.cur_open() {
            break;
        }
        prev = Some(*s);
    }
}

/// The program's end: run the queued jobs, take the exit code, tear
/// the top level down when asked (`ssa_lower_teardown`), exit with the
/// code. `exit_code` is the module
/// body's exit-code call (`__torajs_module_exit_code`), which runs
/// the unhandled-rejection sweep itself.
fn drain_and_exit(ctx: &mut LowerCtx<'_>, exit_code: Option<FuncId>) {
    // v0.5 T-15.e — drain pending Promise callbacks FIRST,
    // before any top-level teardown: a deferred settle / user
    // `.then` callback runs user code, which must observe the
    // top-level locals, globals and class registry alive.
    // (Draining after the drops ran callbacks against a
    // partially-torn-down world — rotation 348.) The same
    // checkpoint runs FinalizationRegistry cleanup jobs, whose
    // throw is uncaught like any top-level one.
    let drain = crate::ssa_lower_main_exit::begin_drain(ctx);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Call(ctx.intrinsics.host_jobs_drain, vec![]),
    );
    crate::ssa_lower_main_exit::emit_end_throw_check(ctx);
    // P10.5-A3-b — sweep unhandled rejections + capture the
    // exit code while the heap is still fully alive. The
    // reporter resolves a rejected reason's `name` through
    // its class prototype chain, and instance→proto edges
    // are borrowed from the class registry, so the sweep
    // must precede the registry-stake drops below (the
    // rotation-348 promise-pool UAF / rc-underflow family).
    let exit_code = match exit_code {
        Some(fid) => {
            let call = InstKind::Call(fid, vec![]);
            ctx.f.append_inst(ctx.cur_block, call, Type::I32, None)
        }
        None => crate::ssa_lower_main_exit::emit_exit_code(ctx),
    };
    // the `exit` listeners run while the heap is whole; the end leaves
    // the process itself unless a listener throws
    if let (Some(head), Some(end)) = (drain, ctx.scans.process_end) {
        let code = crate::ssa::Operand::Value(exit_code);
        crate::ssa_lower_main_exit::emit_before_exit(ctx, head, code);
        crate::ssa_lower_main_exit::emit_process_end(ctx, end, code);
        ctx.emit_throw_check(None);
    }
    crate::ssa_lower_teardown::emit_main_teardown(ctx);
    crate::ssa_lower_main_exit::emit_exit(ctx, exit_code);
}
