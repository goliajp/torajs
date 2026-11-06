//! The mock module the `test` module imports goes when no code can
//! read a mock tracker.
//!
//! `test.mock`, the `mock` export and a test context's `mock` are the
//! only ways to a tracker, and a program reaches one only through a
//! value `test` hands it: one of the module's exports, or the context a
//! test's function or a hook is called with. Each of those the program
//! may only call, or read one of [`EXPORT_MEMBERS`] off and call that;
//! a function literal it hands such a call takes the context the same
//! way: it reads only `name` off its first parameter, or calls the
//! context's `test` directly the same way again. Then no code
//! holds one of those values: none reads a tracker by name, by a
//! computed key, or by enumerating, copying or printing the value, all
//! of which need the value. The mock module's declarations go, and so
//! do the `mock` export, its store into `test`, a context's `mock`
//! accessor and each call of one of the module's functions (a test's
//! mocks reset once it ends); what else `test` built of them reads
//! `undefined`.
//!
//! Anything else keeps the module: a read of the `mock` export, one of
//! the values passed on, stored, compared or constructed, an argument
//! of such a call that is no literal and no function literal (it may
//! be a function the context is handed to), a function literal with a
//! default value or a rest first parameter, or one reading `arguments`,
//! and a direct eval anywhere.

use super::{has_direct_eval, in_builtin};
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt, top_ref_frames, top_ref_sites};
use crate::modules::TestDecls;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// The members of an export a program may read and call without
/// reaching a tracker: each one runs or declares a test or a hook.
/// Any other (`mock`, `bind`, `valueOf`, `hasOwnProperty`, ...) may hand
/// the value or a tracker on, or tell whether the tracker is there.
const EXPORT_MEMBERS: [&str; 11] = [
    "skip",
    "todo",
    "only",
    "test",
    "it",
    "describe",
    "suite",
    "before",
    "after",
    "beforeEach",
    "afterEach",
];

/// Drop what the module doc says goes when no code can reach a tracker.
pub(super) fn drop_unreachable_mock(
    ast: &mut Ast,
    builtin_exprs: &[Range<usize>],
    decls: &TestDecls,
) {
    // a program whose walk landed no mock module
    if decls.mock.is_empty() {
        return;
    }
    let mut mock = mock_names(ast, decls);
    let trackers = trackers(ast, decls, &mock);
    if reaches_tracker(ast, builtin_exprs, decls, &trackers) {
        return;
    }
    mock.extend(trackers);
    let gone: Vec<bool> = (ast.stmts.iter())
        .map(|s| match s {
            // `test.mock = mock`
            Stmt::Expr(e) => {
                in_builtin(builtin_exprs, *e)
                    && matches!(ast.get_expr(*e), Expr::Assign { target, value }
                    if matches!(ast.get_expr(*target), Expr::Member { .. })
                        && matches!(ast.get_expr(*value), Expr::Ident(n) if mock.contains(n)))
            }
            _ => decl_name(s).is_some_and(|n| mock.contains(n)),
        })
        .collect();
    for (s, _) in ast.stmts.iter().zip(&gone).filter(|(_, g)| **g) {
        if let Stmt::LetDecl { name, .. } = s {
            ast.namespace_bindings.remove(name);
        }
    }
    let mut gone = gone.into_iter();
    ast.stmts.retain(|_| !gone.next().unwrap_or(false));
    let names: Vec<String> = mock.into_iter().collect();
    drop_context_accessor(ast, builtin_exprs, &names);
    let mut sites = Vec::new();
    for s in &ast.stmts {
        top_ref_frames(ast, s, &names, &mut |site, _| sites.push(site));
    }
    // a call of a dropped function goes with its arguments
    let calls: HashMap<ExprId, ExprId> = (builtin_exprs.iter().flat_map(|r| r.clone()))
        .filter_map(|i| match &ast.exprs[i] {
            Expr::Call { callee, .. } => Some((*callee, ExprId(i as u32))),
            _ => None,
        })
        .collect();
    for site in sites {
        let at = calls.get(&site).copied().unwrap_or(site);
        ast.exprs[at.0 as usize] = Expr::Ident("undefined".into());
    }
    // no later whole-arena pass may read a dropped statement back
    let floor = builtin_exprs.iter().map(|r| r.start).min().unwrap_or(0);
    crate::modules::sweep_dead_exprs(ast, floor);
}

/// Take a context's `mock` accessor out of the object `test` builds:
/// no code holds a context to read it from.
fn drop_context_accessor(ast: &mut Ast, builtin_exprs: &[Range<usize>], names: &[String]) {
    let builds_one = |ast: &Ast, v: ExprId| {
        let Expr::ArrowFn { body, .. } = ast.get_expr(v) else {
            return false;
        };
        let mut hit = false;
        for s in body {
            top_ref_frames(ast, s, names, &mut |_, _| hit = true);
        }
        hit
    };
    for i in builtin_exprs.iter().flat_map(|r| r.clone()) {
        let Expr::ObjectLit { fields } = &ast.exprs[i] else {
            continue;
        };
        let keep: Vec<bool> = (fields.iter())
            .map(|(k, v)| k.as_str() != Some("__getter_mock") || !builds_one(ast, *v))
            .collect();
        if let Expr::ObjectLit { fields } = &mut ast.exprs[i]
            && keep.contains(&false)
        {
            let mut keep = keep.into_iter();
            fields.retain(|_| keep.next().unwrap_or(true));
        }
    }
}

fn decl_name(s: &Stmt) -> Option<&str> {
    match s {
        Stmt::FnDecl { name, .. } | Stmt::LetDecl { name, .. } | Stmt::ClassDecl { name, .. } => {
            Some(name.as_str())
        }
        _ => None,
    }
}

/// The mock module's declarations and the `const`s of `test` that only
/// rename one of them.
fn mock_names(ast: &Ast, decls: &TestDecls) -> HashSet<String> {
    let mut mock = decls.mock.clone();
    loop {
        let more: Vec<String> = (ast.stmts.iter())
            .filter_map(|s| match s {
                Stmt::LetDecl { name, init, .. }
                    if decls.test.contains(name) && !mock.contains(name) =>
                {
                    matches!(ast.get_expr(*init), Expr::Ident(n) if mock.contains(n))
                        .then(|| name.clone())
                }
                _ => None,
            })
            .collect();
        if more.is_empty() {
            return mock;
        }
        mock.extend(more);
    }
}

/// The `const`s of `test` holding a tracker: the `mock` export.
fn trackers(ast: &Ast, decls: &TestDecls, mock: &HashSet<String>) -> HashSet<String> {
    let mut held = HashSet::new();
    loop {
        let before = held.len();
        for s in &ast.stmts {
            let Stmt::LetDecl { name, init, .. } = s else {
                continue;
            };
            let tracker = match ast.get_expr(*init) {
                Expr::New { class_name, .. } => mock.contains(class_name),
                Expr::Ident(n) => held.contains(n),
                _ => false,
            };
            if tracker && decls.test.contains(name) {
                held.insert(name.clone());
            }
        }
        if held.len() == before {
            return held;
        }
    }
}

/// Whether some code outside the built-in modules may read a tracker.
fn reaches_tracker(
    ast: &Ast,
    builtin_exprs: &[Range<usize>],
    decls: &TestDecls,
    trackers: &HashSet<String>,
) -> bool {
    if has_direct_eval(ast) {
        return true;
    }
    // the exports, and a namespace object holding one
    let mut values: Vec<String> = decls.test.iter().cloned().collect();
    values.extend(
        (ast.namespace_bindings.iter())
            .filter(|(_, fields)| fields.iter().any(|(_, l)| decls.test.contains(l)))
            .map(|(n, _)| n.clone()),
    );
    let mut sites = Vec::new();
    for s in &ast.stmts {
        top_ref_frames(ast, s, &values, &mut |site, _| sites.push(site));
    }
    let uses = Uses::of(ast);
    let mut seen = HashSet::new();
    for site in sites {
        if in_builtin(builtin_exprs, site) {
            continue;
        }
        // a node two parents share is no single use
        let named = match ast.get_expr(site) {
            Expr::Ident(n) => !trackers.contains(n),
            _ => false,
        };
        if !seen.insert(site) || !named || !uses.called_through(ast, site) {
            return true;
        }
    }
    false
}

/// Where each node sits in its parent, as far as the walk asks.
struct Uses {
    /// A member access's receiver → the access.
    member_of: HashMap<ExprId, ExprId>,
    /// A call's callee → the call.
    call_of: HashMap<ExprId, ExprId>,
}

impl Uses {
    fn of(ast: &Ast) -> Uses {
        let mut uses = Uses {
            member_of: HashMap::new(),
            call_of: HashMap::new(),
        };
        for (i, e) in ast.exprs.iter().enumerate() {
            match e {
                Expr::Member { obj, .. } => {
                    uses.member_of.insert(*obj, ExprId(i as u32));
                }
                Expr::Call { callee, .. } => {
                    uses.call_of.insert(*callee, ExprId(i as u32));
                }
                _ => {}
            }
        }
        uses
    }

    /// The member `name` read off `e`, when `e` is a receiver.
    fn member<'a>(&self, ast: &'a Ast, e: ExprId) -> Option<(ExprId, &'a str)> {
        let m = *self.member_of.get(&e)?;
        match ast.get_expr(m) {
            Expr::Member { name, .. } => Some((m, name.as_str())),
            _ => None,
        }
    }

    /// Whether the value at `e` is only called, directly or through
    /// [`EXPORT_MEMBERS`], with arguments that cannot hand the context on.
    fn called_through(&self, ast: &Ast, mut e: ExprId) -> bool {
        loop {
            if let Some(&call) = self.call_of.get(&e) {
                return self.args_hold_nothing(ast, call);
            }
            match self.member(ast, e) {
                Some((m, name)) if EXPORT_MEMBERS.contains(&name) => e = m,
                _ => return false,
            }
        }
    }

    fn args_hold_nothing(&self, ast: &Ast, call: ExprId) -> bool {
        let Expr::Call { args, .. } = ast.get_expr(call) else {
            return false;
        };
        args.iter().all(|a| self.arg_holds_nothing(ast, *a))
    }

    /// Whether the argument `a` is a value no function can be made of,
    /// or a function literal taking the context as [`Self::takes_context`].
    fn arg_holds_nothing(&self, ast: &Ast, a: ExprId) -> bool {
        match ast.get_expr(a) {
            Expr::String(_)
            | Expr::Number(_)
            | Expr::BigInt { .. }
            | Expr::Bool(_)
            | Expr::Null => true,
            Expr::Ident(n) => n == "undefined",
            // a sum is a string or a number
            Expr::BinOp { op: BinOp::Add, .. } => true,
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => {
                self.arg_holds_nothing(ast, *then_branch)
                    && self.arg_holds_nothing(ast, *else_branch)
            }
            // an options object; a parser-synthesized key is a spread,
            // an accessor or a computed key
            Expr::ObjectLit { fields } => fields.iter().all(|(k, v)| {
                k.as_str().is_some_and(|k| !k.starts_with("__")) && self.arg_holds_nothing(ast, *v)
            }),
            Expr::ArrowFn { params, body, .. } => self.takes_context(ast, params, body),
            _ => false,
        }
    }

    /// Whether a function literal reads only `name` off its first
    /// parameter, or calls its `test` directly as [`Self::called_through`]
    /// asks of an export.
    fn takes_context(&self, ast: &Ast, params: &[Param], body: &[Stmt]) -> bool {
        // a function taking no parameter still reads the context there
        if params.iter().any(|p| p.default.is_some())
            || (body.iter()).any(|s| !top_ref_sites(ast, s, "arguments", &[]).is_empty())
        {
            return false;
        }
        let Some(first) = params.first() else {
            return true;
        };
        if first.is_rest {
            return false;
        }
        let mut seen = HashSet::new();
        (body.iter())
            .flat_map(|s| top_ref_sites(ast, s, &first.name, &[]))
            .all(|site| {
                seen.insert(site)
                    && matches!(ast.get_expr(site), Expr::Ident(_))
                    && match self.member(ast, site) {
                        Some((m, "test")) => {
                            (self.call_of.get(&m)).is_some_and(|c| self.args_hold_nothing(ast, *c))
                        }
                        Some((_, name)) => name == "name",
                        None => false,
                    }
            })
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::Stmt;

    /// Whether the program `src` keeps the mock module's tracker class
    /// once it links.
    fn keeps_mock(tag: &str, src: &str) -> bool {
        let dir =
            std::env::temp_dir().join(format!("torajs-test-mock-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("main.ts");
        std::fs::write(&entry, src).unwrap();
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        let conditions = crate::modules::DEFAULT_CONDITIONS;
        let out = crate::modules::resolve_imports(&mut ast, &dir, Some(&entry), conditions);
        std::fs::remove_dir_all(&dir).unwrap();
        out.expect("resolve");
        (ast.stmts.iter())
            .any(|s| matches!(s, Stmt::ClassDecl { name, .. } if name.ends_with("MockTracker")))
    }

    #[test]
    fn a_program_that_reads_no_mock_links_none() {
        let src = "import { test, it, describe, beforeEach } from \"node:test\";\n\
                   beforeEach((t) => console.log(t.name));\n\
                   describe(\"s\", () => { it(\"a\", () => {}); });\n\
                   test.skip(\"b\", { todo: \"x\" }, () => {});\n\
                   test(`c ${1}`, async (t) => { await t.test(\"d\", (t) => console.log(t.name)); });\n";
        assert!(!keeps_mock("none", src));
    }

    #[test]
    fn every_way_to_a_tracker_keeps_it() {
        let cases = [
            "import { mock } from \"node:test\";\nmock.fn();\n",
            "import { mock as m } from \"node:test\";\nm.fn();\n",
            "import { test } from \"node:test\";\ntest.mock.fn();\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => t.mock.fn());\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => console.log(t));\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => t[\"mo\" + \"ck\"]);\n",
            "import { test } from \"node:test\";\nconsole.log(test);\n",
            "import { test } from \"node:test\";\nconst f = (t: any) => t.mock;\ntest(\"a\", f);\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => t.test(\"b\", (u) => u.mock));\n",
            "import { test } from \"node:test\";\ntest(\"a\", function () { return arguments[0].mock; });\n",
            "import * as nt from \"node:test\";\nconst x = nt;\nconsole.log(x);\n",
            "import { test } from \"node:test\";\ntest.bind(null)(\"a\", (t) => t.mock.fn());\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => t.valueOf().mock.fn());\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => t.valueOf().test(\"b\", (u) => u.mock));\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => console.log(t.hasOwnProperty(\"mock\")));\n",
            "import { test } from \"node:test\";\nconsole.log(test.hasOwnProperty(\"mock\"));\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => console.log(t.propertyIsEnumerable(\"mock\")));\n",
            // the entry's exports are read only by importing it
            "export { mock } from \"node:test\";\nimport * as me from \"./main.ts\";\nme.mock.fn();\n",
            "export * from \"node:test\";\nimport { mock } from \"./main.ts\";\nmock.fn();\n",
        ];
        for (i, src) in cases.iter().enumerate() {
            assert!(keeps_mock(&format!("way{i}"), src), "{src}");
        }
    }
}
