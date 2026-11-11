//! The `process` members past the ones the lowering knows by their
//! shape: `pid`, `execPath`, `execArgv`, `exitCode`, `kill`, the
//! events and `nextTick`. A program that reaches one of them reads every `process` of
//! its own through the injected object, whose class takes these members
//! in place of its plain `exit` (`source::EXT_MEMBERS`); a program that
//! reaches none is left as the rest of the pass leaves it.
//!
//! The program's end goes through `__torajs_process_end`
//! (`load_builtin::PROCESS_END`), in the runtime's reserved spelling so
//! the lowering finds it by that name alone: it calls the end with the
//! code the run would leave with (0, or 1 after an uncaught throw or an
//! unhandled rejection), and `process.exit` calls it too. It runs the
//! `exit` listeners once, in the order they were added, then leaves
//! with `exitCode`, which a listener may have changed. Before that, once
//! the job queue is empty, the lowering asks
//! `__torajs_process_before_exit` (`load_builtin::PROCESS_BEFORE_EXIT`)
//! to emit `beforeExit`, and runs the queue again when a listener
//! queued a job.
//!
//! Every event's listeners live in one table, so a listener for any
//! event is kept and `emit` reaches it. A signal's listener throws where
//! it is added: no host signal reaches a listener yet, and one that
//! silently never ran would read as one that does. So does one for the
//! uncaught-throw and rejection events, whose exits do not run them.

use super::super::super::{Ast, Expr, ExprId};
use super::super::builtin_calls::Shape;
use super::source::{EXT_FNS, EXT_MEMBERS, PLAIN_EXIT};
use std::borrow::Cow;
use std::collections::HashSet;

/// The members whose reach takes the program onto the object. `on` with
/// the literal `"unhandledRejection"` keeps its own lowering.
pub(super) const MEMBERS: [&str; 17] = [
    "pid",
    "execPath",
    "execArgv",
    "exitCode",
    "kill",
    "on",
    "once",
    "off",
    "addListener",
    "prependListener",
    "prependOnceListener",
    "removeListener",
    "removeAllListeners",
    "emit",
    "listeners",
    "listenerCount",
    "nextTick",
];

/// Every top-level name [`EXT_FNS`] adds to the base source, but the two
/// the lowering calls.
const OWN: [&str; 26] = [
    "__ProcessListener",
    "__process_events",
    "__process_on_warning",
    "__process_exit_code",
    "__process_exiting",
    "__process_before_exit_done",
    "__process_trace_hint_shown",
    "__ProcessTypeError",
    "__ProcessRangeError",
    "__ProcessUnhandledError",
    "__ProcessErrnoError",
    "__process_list",
    "__process_listen",
    "__process_unlisten",
    "__process_unlisten_at",
    "__process_unlisten_all",
    "__process_emit",
    "__process_unhandled_error",
    "__process_inspect",
    "__process_code_of",
    "__process_received",
    "__process_number",
    "__process_code",
    "__process_signal",
    "__process_kill",
    "__process_signals",
];

/// The names [`OWN`] adds to the base ones when `ext` holds.
pub(super) fn own(ext: bool) -> impl Iterator<Item = &'static &'static str> + Clone {
    OWN.iter().take(if ext { OWN.len() } else { 0 })
}

/// Whether `call` is `<receiver>.on("unhandledRejection", ...)`, which
/// registers with the promise runtime by its shape.
pub(super) fn unhandled_rejection_on(ast: &Ast, call: &Expr) -> bool {
    let Expr::Call { callee, args, .. } = call else {
        return false;
    };
    matches!(ast.get_expr(*callee), Expr::Member { name, .. } if name == "on")
        && (args.first()).is_some_and(
            |a| matches!(ast.get_expr(*a), Expr::String(s) if s == "unhandledRejection"),
        )
}

/// Whether the access `member` (of `process`) is one of [`MEMBERS`] and
/// not the callee of an `on("unhandledRejection", ...)`.
fn reaches(ast: &Ast, member: ExprId) -> bool {
    let Expr::Member { name, .. } = ast.get_expr(member) else {
        return false;
    };
    MEMBERS.contains(&name.as_str())
        && !(name == "on"
            && (ast.exprs.iter()).any(|e| {
                matches!(e, Expr::Call { callee, .. } if *callee == member)
                    && unhandled_rejection_on(ast, e)
            }))
}

/// Whether the receiver `site` is that of one of [`MEMBERS`].
fn reached(ast: &Ast, shape: &Shape, site: ExprId) -> bool {
    (shape.member_of.get(&site)).is_some_and(|m| reaches(ast, *m))
}

/// Whether one of the `process` receivers `sites` reaches one of
/// [`MEMBERS`].
pub(super) fn wanted(ast: &Ast, shape: &Shape, sites: &[(ExprId, String)]) -> bool {
    sites.iter().any(|(site, _)| reached(ast, shape, *site))
}

/// With the object's own members, the read `site` reads the object,
/// unless it is the receiver of an `on("unhandledRejection", ...)` or
/// the operand of a `typeof`.
pub(super) fn read(
    ast: &Ast,
    shape: &Shape,
    site: ExprId,
    typeof_operands: &HashSet<ExprId>,
) -> Option<ExprId> {
    let on = (shape.member_of.get(&site))
        .is_some_and(|m| matches!(ast.get_expr(*m), Expr::Member { name, .. } if name == "on"));
    let kept = on && !reached(ast, shape, site);
    (!kept && !typeof_operands.contains(&site)).then_some(site)
}

/// The base source `base`, with these members in place of its plain
/// `exit` when `ext` holds.
pub(super) fn source(base: &str, ext: bool) -> Cow<'_, str> {
    if !ext {
        return Cow::Borrowed(base);
    }
    Cow::Owned(base.replacen(PLAIN_EXIT, EXT_MEMBERS, 1) + EXT_FNS)
}
