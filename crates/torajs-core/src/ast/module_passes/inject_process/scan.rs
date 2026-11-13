//! The entry scan of the process pass: one walk of the arena that
//! answers whether the program needs the pass at all.

use super::super::super::{Ast, Expr, ExprId};
use super::{Argv, ext};
use crate::modules::load_builtin::is_process;

/// Whether every `process` of the arena is one [`inject`] leaves as it
/// is, and the `process.argv` reads: the receiver of a member other than `env` / `stdout` / `stderr` /
/// `stdin` and the object's own (`ext::MEMBERS`) and `version` / `versions`, of `process.env.NAME`
/// read, of a `process.stdout.write(s)` / `process.stderr.write(s)` call
/// or of `process.on("unhandledRejection", f)`; or the operand of `typeof`. One
/// pass, no allocation: each `process` is counted once, and once more
/// from the node that makes it such a receiver. A write to a member of
/// `process` or of one of its members sends the program to [`inject`]:
/// a compound write reads a copy of its target sharing the receiver,
/// which would be counted twice. Each `process.argv` is counted, and so
/// is each index or `.length` read of one. Last, whether the program may
/// spell `process.nextTick`: it does, or the scan stopped early.
pub(super) fn scan_shapes(ast: &Ast) -> (bool, Argv, bool) {
    let is_p = |e: ExprId| matches!(ast.get_expr(e), Expr::Ident(n) if is_process(n));
    // the member name of `process.<name>`
    let on_p = |e: ExprId| match ast.get_expr(e) {
        Expr::Member { obj, name } if is_p(*obj) => Some(name.as_str()),
        _ => None,
    };
    let (mut sites, mut known, mut tick) = (0usize, 0usize, false);
    // the `process.argv` accesses, the last of them, and the reads of one
    let (mut argvs, mut last, mut consumed) = (0usize, ExprId(0), 0usize);
    let argv = |argvs: usize, last: ExprId, consumed: usize| match argvs {
        0 => Argv::None,
        1 if consumed == 1 => Argv::Consumed(last),
        _ => Argv::Many,
    };
    for (i, e) in ast.exprs.iter().enumerate() {
        match e {
            Expr::Ident(n) if is_process(n) => sites += 1,
            Expr::TypeOf { expr } if is_p(*expr) => known += 1,
            // a child is allocated before its parent, so a program with no
            // `process.argv` seen yet skips the lookup; a miss only
            // undercounts, which keeps the binding
            Expr::Index { obj, .. } if argvs > 0 => {
                consumed += usize::from(on_p(*obj) == Some("argv"))
            }
            Expr::Member { obj, name } => {
                let other = is_p(*obj)
                    && !matches!(name.as_str(), "env" | "stdout" | "stderr" | "stdin")
                    && !ext::MEMBERS.contains(&name.as_str())
                    && super::versions::binding(name).is_none();
                if other || on_p(*obj) == Some("env") {
                    known += 1;
                }
                tick |= name == "nextTick" && is_p(*obj);
                if name == "argv" && is_p(*obj) {
                    (argvs, last) = (argvs + 1, ExprId(i as u32));
                }
                consumed +=
                    usize::from(argvs > 0 && name == "length" && on_p(*obj) == Some("argv"));
            }
            Expr::Call { callee, .. } => {
                let Expr::Member { obj, name } = ast.get_expr(*callee) else {
                    continue;
                };
                // registers with the promise runtime by its shape
                known += usize::from(is_p(*obj) && ext::unhandled_rejection_on(ast, e));
                match on_p(*obj) {
                    // `process.env.NAME(...)` reads env as an object
                    Some("env") => return (false, argv(argvs, last, consumed), true),
                    Some("stdout" | "stderr") if name == "write" => known += 1,
                    _ => {}
                }
            }
            Expr::Assign { target, .. }
            | Expr::PostIncr { target, .. }
            | Expr::Delete { expr: target } => {
                if let Expr::Member { obj, .. } | Expr::Index { obj, .. } = ast.get_expr(*target)
                    && (is_p(*obj) || on_p(*obj).is_some())
                {
                    return (false, argv(argvs, last, consumed), true);
                }
            }
            _ => {}
        }
    }
    (sites == known, argv(argvs, last, consumed), tick)
}
