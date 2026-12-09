//! P10.5-A3-b — `main`'s exit-code wire-up.
//!
//! Two thin helpers that keep the bulk of the unhandled-rejection
//! exit-code path out of `ssa_lower.rs` (file-size known-debt #1).
//!
//! - [`declare`] registers the `__torajs_main_exit_code() -> i32`
//!   runtime intrinsic in the module-setup phase. The FuncId is
//!   stashed in `fn_table` under the symbol name so [`emit_ret`]
//!   can look it up later without an `Intrinsics` struct field —
//!   keeps the surface change in `ssa_lower.rs` to a single
//!   call-site at each end.
//! - [`emit_exit`] ends the synthesized `main` through
//!   `__torajs_process_exit(code)`, with the code
//!   `__torajs_main_exit_code` answered: `0` on a clean run and `1`
//!   if the `torajs_promise::unhandled` reporter fired during the
//!   microtask drain.
//!
//! Runtime semantics live in
//! `torajs-promise::unhandled::__torajs_main_exit_code`.

use crate::ssa::{
    BlockId, CallGroup, FuncId, IPred, InstKind, Kernel, Module, Operand, Terminator, Type, ValueId,
};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

const MAIN_EXIT_CODE_SYM: &str = "__torajs_main_exit_code";

/// bug-327 C2.5 — uncaught-throw reporter and exit. Called from
/// `emit_throw_check_inner`'s main-frame propagate branch (a throw that
/// escaped every user frame): reports the pending throw to stderr
/// and leaves with 1. Runtime lives in torajs-throw.
pub(crate) const UNCAUGHT_EXIT_SYM: &str = "__torajs_uncaught_exit";

/// Run the queued jobs with the throw held out of the slot, then the
/// uncaught exit; never returns.
const UNCAUGHT_END_SYM: &str = "__torajs_uncaught_end";

/// The jobs half of [`UNCAUGHT_END_SYM`], for the teardown, which
/// drops the top-level locals between it and the exit.
const UNCAUGHT_RUN_JOBS_SYM: &str = "__torajs_uncaught_run_jobs";

/// Declare the `__torajs_main_exit_code` /
/// `__torajs_uncaught_exit` externs at module setup. Caller
/// passes the module + fn_table being built; we register the
/// symbols and discard the returned FuncIds (reachable via
/// `fn_table[<sym>]` at emit time).
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    declare_intrinsic(module, fn_table, MAIN_EXIT_CODE_SYM, &[], Type::I32);
    declare_intrinsic(module, fn_table, UNCAUGHT_EXIT_SYM, &[], Type::Void);
    declare_intrinsic(module, fn_table, UNCAUGHT_END_SYM, &[], Type::Void);
    declare_intrinsic(module, fn_table, UNCAUGHT_RUN_JOBS_SYM, &[], Type::Void);
}

/// Emit `call __torajs_main_exit_code` and answer the exit-code
/// value. Called from `synthesize_main` right after the microtask
/// drain and BEFORE the top-level teardown (locals / globals drops +
/// cycle drain): the sweep inside fires the unhandled-rejection
/// reporter, which walks a rejected reason's prototype chain, and a
/// class instance's proto edge is borrowed from the class registry —
/// sweeping after the registry stakes were dropped read freed proto
/// cells (the rotation-348 promise-pool UAF / rc-underflow family).
pub(crate) fn emit_exit_code(ctx: &mut LowerCtx) -> crate::ssa::ValueId {
    let fid = ctx
        .fn_table
        .kernel(MAIN_EXIT_CODE_SYM)
        .expect("__torajs_main_exit_code must be declared before main emit");
    ctx.f
        .append_inst(ctx.cur_block, InstKind::call(fid, vec![]), Type::I32, None)
}

/// Leave the process with `exit_code`: `call __torajs_process_exit`
/// (flush stdout and stderr, census lines under cfg, the exit syscall).
/// It never returns, so the block ends in `unreachable`: a `ret` there
/// would be dead code that still costs an epilogue at every exit site.
/// Every way out of the top level ends here: the fall-through end of
/// `main`, the uncaught throw, and `process.exit(n)` itself.
pub(crate) fn emit_exit(ctx: &mut LowerCtx, exit_code: crate::ssa::ValueId) {
    let wide = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ZExtI32ToI64(Operand::Value(exit_code)),
        Type::I64,
        None,
    );
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::call(ctx.intrinsics.process_exit, vec![Operand::Value(wide)]),
    );
    let cb = ctx.cur_block;
    ctx.f.set_term(cb, Terminator::Unreachable);
}

/// The end of a throw that escaped every frame of `main`, once the
/// for-ofs it leaves have closed: the module's evaluation rejects
/// (§16.2.1.5.3), the queued jobs still run (§9.5) with the top-level
/// locals alive and the throw held out of the slot, then the process
/// leaves through the report. The host reports one error and ends
/// there, as node does: a queueMicrotask job that throws reports its
/// own error and ends the process from the job, and the rejections the
/// jobs left unhandled are not swept.
///
/// Each site ends in its own call that does not return, the shape of
/// the exit before the jobs ran: the queue runs inside the runtime
/// (`__torajs_uncaught_end`), through the checkpoint the first queued
/// job installed, so nothing is linked or run for a program that
/// queues none. Under the teardown the locals drop after the jobs ran
/// and before the report. Answers the kernel called first, which takes
/// the pending throw.
pub(crate) fn emit_uncaught_end(ctx: &mut LowerCtx) -> Kernel {
    if crate::ssa_lower_teardown::on() {
        let run_jobs = ctx
            .fn_table
            .kernel(UNCAUGHT_RUN_JOBS_SYM)
            .expect("declared with its kernel");
        let b = ctx.cur_block;
        ctx.f.append_void(b, InstKind::call(run_jobs, vec![]));
        crate::ssa_lower_teardown::emit_local_drops(ctx);
        emit_uncaught_exit(ctx);
        return run_jobs;
    }
    let end = ctx
        .fn_table
        .kernel(UNCAUGHT_END_SYM)
        .expect("declared with its kernel");
    emit_leave(ctx, end);
    end
}

/// A throw that escaped `main`: `emit_uncaught_process_end`, whose
/// call of the end's listeners leaves a throw to the kernel
/// [`emit_uncaught_end`] calls next.
pub(crate) fn emit_uncaught(ctx: &mut LowerCtx) {
    let listeners = emit_uncaught_process_end(ctx);
    let taker = emit_uncaught_end(ctx);
    if let Some(g) = listeners {
        g.taken_by(ctx.f, taker);
    }
}

/// The throw check after the program end's drain: a job that threw
/// there is uncaught, reported at once with no second drain, as the
/// drain already stopped at a cleanup job that threw.
pub(crate) fn emit_end_throw_check(ctx: &mut LowerCtx) {
    let active = ctx.emit_throw_active_load();
    let cmp = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Ne, Operand::Value(active), Operand::ConstI64(0)),
        Type::Bool,
        None,
    );
    let normal_blk = ctx.f.add_block();
    let throw_blk = ctx.f.add_block();
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(cmp),
            then_blk: throw_blk,
            else_blk: normal_blk,
        },
    );
    ctx.cur_block = throw_blk;
    crate::ssa_lower_teardown::emit_local_drops(ctx);
    emit_uncaught_exit(ctx);
    ctx.cur_block = normal_blk;
}

/// Leave the process from a throw that escaped `main`:
/// `call __torajs_uncaught_exit` (the report, then
/// `__torajs_process_exit`), which never returns. The block ends in a
/// dead `ret`, not `Unreachable`: lowering reads `Unreachable` as a block
/// still open, and would append the statements after the throw and the
/// whole program end to it.
pub(crate) fn emit_uncaught_exit(ctx: &mut LowerCtx) {
    let fid = ctx
        .fn_table
        .kernel(UNCAUGHT_EXIT_SYM)
        .expect("__torajs_uncaught_exit declared in module setup");
    emit_leave(ctx, fid);
}

/// `call fid` of a runtime exit that does not return, closing the block.
fn emit_leave(ctx: &mut LowerCtx, fid: crate::ssa::Kernel) {
    let cb = ctx.cur_block;
    ctx.f.append_void(cb, InstKind::call(fid, vec![]));
    ctx.f
        .set_term(cb, Terminator::Ret(Some(Operand::ConstI32(1))));
}

/// A throw that escaped `main`, in a program with the injected
/// `process` object's end: run the queued jobs, report it and leave
/// through that end, so the `exit` listeners run with 1. Emitted before
/// the top-level locals drop, as a listener may read them; the
/// [`emit_uncaught_end`] after it is reached only when a listener
/// throws, and in every program without that end.
fn emit_uncaught_process_end(ctx: &mut LowerCtx) -> Option<CallGroup> {
    let end = ctx.scans.process_end?;
    let report = ctx
        .fn_table
        .kernel(crate::ssa_lower_call_class_synth::procx::UNCAUGHT_REPORT)
        .expect("declared with its kernel");
    ctx.f
        .append_void(ctx.cur_block, InstKind::call(report, vec![]));
    Some(emit_process_end(ctx, end, Operand::ConstI32(1)))
}

/// Ahead of the queue drain at the program's end, in a program with the
/// injected `process` object's end: a block of its own to come back to.
/// `None` for every other program.
pub(crate) fn begin_drain(ctx: &mut LowerCtx) -> Option<BlockId> {
    ctx.scans.process_end?;
    let head = ctx.f.add_block();
    let cb = ctx.cur_block;
    ctx.f.set_term(cb, Terminator::Br(head));
    ctx.cur_block = head;
    Some(head)
}

/// After the drain begun at `head` and the run's exit code `code`: when
/// the run has not failed, emit `beforeExit`
/// (`load_builtin::PROCESS_BEFORE_EXIT`), and drain again while a
/// listener queued a job, as Node runs its loop again.
pub(crate) fn emit_before_exit(ctx: &mut LowerCtx, head: BlockId, code: Operand) {
    let before = ctx.fn_table[crate::modules::load_builtin::PROCESS_BEFORE_EXIT];
    let pending = ctx
        .fn_table
        .kernel(crate::ssa_lower_call_class_synth::procx::JOBS_PENDING)
        .expect("declared with its kernel");
    let (emit, done) = (ctx.f.add_block(), ctx.f.add_block());
    let ok = InstKind::ICmp(IPred::Eq, code, Operand::ConstI32(0));
    let ok = ctx.f.append_inst(ctx.cur_block, ok, Type::Bool, None);
    let cb = ctx.cur_block;
    ctx.f.set_term(cb, cond_br(ok, emit, done));
    ctx.cur_block = emit;
    let called = ctx.call_user(before, vec![], None);
    ctx.check_always(called.group, None);
    let cb = ctx.cur_block;
    let n = ctx
        .f
        .append_inst(cb, InstKind::call(pending, vec![]), Type::I64, None);
    let more = InstKind::ICmp(IPred::Ne, Operand::Value(n), Operand::ConstI64(0));
    let more = ctx.f.append_inst(cb, more, Type::Bool, None);
    ctx.f.set_term(cb, cond_br(more, head, done));
    ctx.cur_block = done;
}

fn cond_br(cond: ValueId, then_blk: BlockId, else_blk: BlockId) -> Terminator {
    let cond = Operand::Value(cond);
    Terminator::CondBr {
        cond,
        then_blk,
        else_blk,
    }
}

/// Call the end `end` with the exit code `code`, an I32, widened to the
/// width the end's one `number` parameter took. Answers the call's
/// group.
pub(crate) fn emit_process_end(ctx: &mut LowerCtx, end: FuncId, code: Operand) -> CallGroup {
    let sig = ctx.fn_sig_ids[&end];
    let param = ctx.fn_sigs[sig.0 as usize].0[0];
    let cb = ctx.cur_block;
    let wide = ctx
        .f
        .append_inst(cb, InstKind::ZExtI32ToI64(code), Type::I64, None);
    let arg = match param {
        Type::F64 => {
            let f = InstKind::SiToFp(Operand::Value(wide));
            Operand::Value(ctx.f.append_inst(cb, f, Type::F64, None))
        }
        _ => Operand::Value(wide),
    };
    ctx.f.call_user(cb, end, vec![arg], None).group
}

/// r505 (A12) — release the class object / prototype cells at exit
/// through the by-tag registry. The synthesized prologue
/// (`crate::ast::CLASS_PROLOGUE_FN`) mints the cells and hands its
/// +1 to the registry rather than dropping them at its own return,
/// so main owns the release: for every class tag, read the raw
/// registry bits (`class_cell_raw` / `proto_cell_raw` — a borrow, no
/// rc traffic, and NOT a guard reader, exactly like the prologue's
/// writeback reads) and release only when the slot is non-zero. Zero
/// is the kernel's own "never registered" — a class without a
/// register call, a generic specialization tag aliasing its main
/// slot, or the prologue assumed away by the link judgment — and
/// then there is nothing to release. Class cell first, prototype
/// cell second: the reverse of the prologue's mint order, the order
/// main's scope drop used when the cells were its locals.
pub(crate) fn emit_class_cell_registry_release(ctx: &mut LowerCtx) {
    let mut tags: Vec<u32> = ctx.class_name_to_tag.values().copied().collect();
    tags.sort_unstable();
    tags.dedup();
    for tag in tags {
        for raw_fid in [ctx.intrinsics.class_cell_raw, ctx.intrinsics.proto_cell_raw] {
            let raw = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::call(raw_fid, vec![Operand::ConstI64(tag as i64)]),
                Type::I64,
                None,
            );
            let registered = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::ICmp(IPred::Ne, Operand::Value(raw), Operand::ConstI64(0)),
                Type::Bool,
                None,
            );
            let release_blk = ctx.f.add_block();
            let after = ctx.f.add_block();
            ctx.f.set_term(
                ctx.cur_block,
                Terminator::CondBr {
                    cond: Operand::Value(registered),
                    then_blk: release_blk,
                    else_blk: after,
                },
            );
            let cell = ctx.f.append_inst(
                release_blk,
                InstKind::IntToPtr(Operand::Value(raw)),
                Type::Any,
                None,
            );
            ctx.f.append_void(
                release_blk,
                InstKind::call(
                    ctx.intrinsics.class_cell_release,
                    vec![Operand::Value(cell)],
                ),
            );
            ctx.f.set_term(release_blk, Terminator::Br(after));
            ctx.cur_block = after;
        }
    }
}
