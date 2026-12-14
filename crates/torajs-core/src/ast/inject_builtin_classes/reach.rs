//! Can this program OBSERVE a native error's instance shape? — the
//! reachability gate for the runtime-thrown force-inject (RFC
//! 20260825-injection-reachability 刀 B).
//!
//! The injected Error hierarchy is what a runtime raise builds its
//! catchable instance from. A program that can never LOOK at that
//! instance doesn't need the classes: the raise degrades to the
//! named bare-string fallback (`torajs-throw::throw_native_str`,
//! `"<Name>: <msg>"` since 刀 A), which both reporters render as they
//! render the instance (the uncaught one prints the text, the
//! unhandled-rejection one leaves its `error: ` label off a fallback
//! string). Observation happens through exactly three doors, each
//! answered conservatively from the AST arena (any hit = inject; the
//! gate can only ever SKIP for programs where all three doors are
//! provably closed):
//!
//! 1. **catch face** — a `try`/`catch` receives the thrown value; a
//!    user `throw` implies error-flow the program is exercising on
//!    purpose.
//! 2. **rejection face** — in async/promise context a runtime raise
//!    becomes a rejection value, and a rejection reason reaches
//!    program code only through a handler: the second argument of
//!    `then`, `catch` / `finally`, the `Promise` statics, or a
//!    `process` listener. An `await` hands it on to the awaiting
//!    function's own promise, which only door 1 can stop. So
//!    `p.then(f)` with exactly one plain argument opens nothing,
//!    while every other spelling of `then` (two arguments, a spread,
//!    the method read as a value) does — and once `then` stays
//!    closed, so must the ways of reaching a promise's methods
//!    without spelling them (`handler_reachable_unnamed`).
//! 3. **name face** — the existing `referenced` gate (bare Ident /
//!    `new` / member / `catch (e: T)` annotation) already implies
//!    injection per class; the caller ORs it in.

use crate::ast::{Ast, Expr, ExprId};
use std::collections::HashSet;

/// Globals that answer or schedule promises whose reasons the
/// program can then read (`Promise.allSettled`, a thenable job, ...).
const PROMISE_GLOBALS: [&str; 4] = ["Promise", "queueMicrotask", "fetch", "Bun"];

/// Globals that reach a promise's methods or the `Promise`
/// constructor without spelling either: prototype walks
/// (`Object.getPrototypeOf`, `Reflect.get`), code built at run time,
/// the global object read by a computed key, and the disposal
/// protocol, which combines errors into a `SuppressedError`.
const REFLECTING_GLOBALS: [&str; 6] = [
    "Object",
    "Reflect",
    "globalThis",
    "Symbol",
    "DisposableStack",
    "AsyncDisposableStack",
];

/// Member names that lead from a promise to its constructor or
/// prototype, and so to every static and method.
const REFLECTING_MEMBERS: [&str; 2] = ["constructor", "__proto__"];

/// `process` members that reach its listeners; an
/// `unhandledRejection` listener is handed the reason.
const PROCESS_LISTENERS: [&str; 8] = [
    "on",
    "once",
    "addListener",
    "prependListener",
    "prependOnceListener",
    "emit",
    "listeners",
    "rawListeners",
];

/// True when any of the observation doors is open — the caller
/// keeps today's force-inject. False ⇔ a native raise in this
/// program can only ever surface through the two reporters.
pub(crate) fn instance_shape_observable(ast: &Ast) -> bool {
    // Door 1 — catch face. The parser-recorded flag, NOT an
    // `ast.stmts` scan: that vec holds only the top level (statement
    // bodies are inline, not arena-flat), so a scan misses a
    // try/catch inside a function body — which is where almost every
    // real one lives (the first gate build failed 181 conformance
    // cases exactly this way).
    // code compiled at run time may catch a native raise itself
    ast.compiles_strings || ast.has_try_or_throw || rejection_handler_reachable(ast)
}

/// Door 2 — the rejection face (module doc). `await` itself leaves no
/// AST node (the L.2 desugar reads `.value`), and a dynamic `import()`
/// answers a promise from a module the scan cannot see into.
fn rejection_handler_reachable(ast: &Ast) -> bool {
    if ast.dyn_import_present {
        return true;
    }
    // the machinery set is as large as the async bodies' settle calls,
    // and the `then` callees are walked for only once a `then` is seen:
    // a program naming neither pays the one pass it always paid
    let machinery = machinery_receivers(ast);
    let mut thens = Vec::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        match e {
            Expr::Ident(n) if PROMISE_GLOBALS.contains(&n.as_str()) => {
                if !machinery.contains(&ExprId(i as u32)) {
                    return true;
                }
            }
            Expr::Member { obj, name } | Expr::OptChain { obj, name } => match name.as_str() {
                "catch" | "finally" => return true,
                "then" if !machinery.contains(obj) => thens.push(ExprId(i as u32)),
                _ => {}
            },
            _ => {}
        }
    }
    if !thens.is_empty() {
        let one_arg_then = one_arg_then_callees(ast);
        if thens.iter().any(|id| !one_arg_then.contains(id)) {
            return true;
        }
    }
    // with neither, every promise the program holds came from a host
    // call it never asks for a handler — the gate's answer before the
    // `then` door was narrowed
    if ast.async_fns.is_empty() && thens.is_empty() {
        return false;
    }
    handler_reachable_unnamed(ast)
}

/// The receivers of the async machinery's own promise operations
/// (`Ast::synth_promise_static_calls`): the `Promise` of each settle
/// call an async body is rewritten into, and the driver's awaited
/// promise. They are not the program reaching a handler: the settle
/// calls hand the body's value or thrown reason on to the function's
/// own promise, as `await` does.
fn machinery_receivers(ast: &Ast) -> HashSet<ExprId> {
    let mut out = HashSet::new();
    for &id in &ast.synth_promise_static_calls {
        match ast.get_expr(id) {
            Expr::Call { callee, .. } => {
                if let Expr::Member { obj, .. } = ast.get_expr(*callee) {
                    out.insert(*obj);
                }
            }
            Expr::Ident(_) | Expr::UndefSlot(_) => {
                out.insert(id);
            }
            _ => {}
        }
    }
    out
}

/// The `then` members that are the callee of a call with exactly one
/// argument, not spread: an `onFulfilled` alone, which never sees a
/// reason.
fn one_arg_then_callees(ast: &Ast) -> HashSet<ExprId> {
    let mut out = HashSet::new();
    for e in &ast.exprs {
        let (Expr::Call { callee, args } | Expr::OptCall { callee, args }) = e else {
            continue;
        };
        let [arg] = args.as_slice() else {
            continue;
        };
        if matches!(ast.get_expr(*arg), Expr::Spread { .. }) {
            continue;
        }
        if matches!(ast.get_expr(*callee),
            Expr::Member { name, .. } | Expr::OptChain { name, .. } if name == "then")
        {
            out.insert(*callee);
        }
    }
    out
}

/// A promise's handlers reached without the program spelling `then`,
/// `catch` or `finally`: through a computed key, a reflecting global,
/// the constructor or prototype member, a `with` scope, or a
/// `process` listener.
fn handler_reachable_unnamed(ast: &Ast) -> bool {
    if ast.has_with_stmt {
        return true;
    }
    let mut quiet_process = HashSet::new();
    for e in &ast.exprs {
        if let Expr::Member { obj, name } | Expr::OptChain { obj, name } = e
            && !PROCESS_LISTENERS.contains(&name.as_str())
            && matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "process")
        {
            quiet_process.insert(*obj);
        }
    }
    ast.exprs.iter().enumerate().any(|(i, e)| match e {
        Expr::Ident(n) if n == "process" => !quiet_process.contains(&ExprId(i as u32)),
        Expr::Ident(n) => {
            REFLECTING_GLOBALS.contains(&n.as_str())
                || super::super::dynamic_code::names_code_global(n)
        }
        Expr::Member { name, .. } | Expr::OptChain { name, .. } => {
            REFLECTING_MEMBERS.contains(&name.as_str())
        }
        Expr::Index { index, .. } | Expr::OptIndex { index, .. } => {
            key_reaches_handler(ast.get_expr(*index))
        }
        _ => false,
    })
}

/// A computed key that may name a promise method or the way to one:
/// anything but a number, or a string other than those names.
fn key_reaches_handler(key: &Expr) -> bool {
    match key {
        Expr::Number(_) => false,
        Expr::String(s) => s.as_str().is_none_or(|s| {
            matches!(s, "then" | "catch" | "finally") || REFLECTING_MEMBERS.contains(&s)
        }),
        _ => true,
    }
}

#[cfg(test)]
mod tests;
