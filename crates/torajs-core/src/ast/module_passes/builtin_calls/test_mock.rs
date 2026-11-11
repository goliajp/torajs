//! The mock module the `test` module imports goes when no code can
//! read a mock tracker.
//!
//! `test.mock`, the `mock` export and a test context's `mock` are the
//! only ways to a tracker, and a program reaches one only through a
//! value `test` hands it: one of the module's exports, or the context a
//! test's function or a hook is called with. Each of those the program
//! may only call, or read one of [`uses::EXPORT_MEMBERS`] off and call that;
//! a function literal it hands such a call takes the context the same
//! way: it only reads members off its first parameter that hand the
//! context on to nothing but such literals again (its `name`, `test`,
//! `diagnostic`, ...), and, a function expression called on the
//! context, reads no `this`. Then no code holds one of those values,
//! and the context members nobody read go ([`context`]). When neither
//! the `mock` export nor a context's `mock` is read either, none reads
//! a tracker by name, by a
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
use crate::ast::{AccessorKind, Ast, ClassMethod, Expr, ExprId, Stmt, top_ref_frames};
use crate::modules::TestDecls;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

mod context;
mod uses;
use uses::{Reach, Uses};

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
    let reach = reach(ast, builtin_exprs, decls, &trackers);
    if reach.escapes {
        return;
    }
    let floor = builtin_exprs.iter().map(|r| r.start).min().unwrap_or(0);
    if reach.tracker {
        if context::drop_unread_members(ast, decls, &reach.members) {
            crate::modules::sweep_dead_exprs(ast, floor);
        }
        return;
    }
    context::drop_unread_members(ast, decls, &reach.members);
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
    crate::modules::sweep_dead_exprs(ast, floor);
}

/// Take a context's `mock` getter out of the class `test` declares for
/// it: no code holds a context to read it from.
fn drop_context_accessor(ast: &mut Ast, builtin_exprs: &[Range<usize>], names: &[String]) {
    let builds_one = |ast: &Ast, m: &ClassMethod| {
        let mut hit = false;
        if m.name.as_str() == Some("mock") && m.accessor_kind == Some(AccessorKind::Getter) {
            for s in &m.body {
                top_ref_frames(ast, s, names, &mut |site, _| {
                    hit = hit || in_builtin(builtin_exprs, site)
                });
            }
        }
        hit
    };
    for i in 0..ast.stmts.len() {
        let Stmt::ClassDecl { methods, .. } = &ast.stmts[i] else {
            continue;
        };
        let keep: Vec<bool> = methods.iter().map(|m| !builds_one(ast, m)).collect();
        if let Stmt::ClassDecl { methods, .. } = &mut ast.stmts[i]
            && keep.contains(&false)
        {
            let mut keep = keep.into_iter();
            methods.retain(|_| keep.next().unwrap_or(true));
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

/// What code outside the built-in modules does with the values of
/// `test`: whether one escapes the walk, whether a tracker is read, and
/// what is read off a context.
fn reach(
    ast: &Ast,
    builtin_exprs: &[Range<usize>],
    decls: &TestDecls,
    trackers: &HashSet<String>,
) -> Reach {
    let mut reach = Reach::default();
    if has_direct_eval(ast) {
        reach.escapes = true;
        return reach;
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
        let followed = seen.insert(site)
            && match ast.get_expr(site) {
                Expr::Ident(n) if trackers.contains(n) => {
                    reach.tracker = true;
                    true
                }
                Expr::Ident(_) => uses.called_through(ast, site, &mut reach),
                _ => false,
            };
        if !followed {
            reach.escapes = true;
            return reach;
        }
    }
    reach
}

#[cfg(test)]
mod tests {
    use crate::ast::{AccessorKind, Stmt};

    /// The program `src` once it links.
    fn linked(tag: &str, src: &str) -> crate::ast::Ast {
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
        ast
    }

    /// Whether the program `src` keeps the mock module's tracker class
    /// once it links; the context's `mock` getter stays exactly when
    /// the tracker does.
    fn keeps_mock(tag: &str, src: &str) -> bool {
        let ast = linked(tag, src);
        let kept = (ast.stmts.iter())
            .any(|s| matches!(s, Stmt::ClassDecl { name, .. } if name.ends_with("MockTracker")));
        let getter = ast.stmts.iter().any(|s| match s {
            Stmt::ClassDecl { methods, .. } => (methods.iter()).any(|m| {
                m.name.as_str() == Some("mock") && m.accessor_kind == Some(AccessorKind::Getter)
            }),
            _ => false,
        });
        assert_eq!(kept, getter, "{src}");
        kept
    }

    /// The members of a test's context that come and go with what is
    /// read, as `src` keeps them once it links, and the labels of the
    /// runner's blocks that go with them it keeps.
    fn context_members(tag: &str, src: &str) -> (Vec<String>, Vec<String>) {
        let ast = linked(tag, src);
        let mut kept = Vec::new();
        for s in &ast.stmts {
            if let Stmt::ClassDecl { name, methods, .. } = s
                && name.ends_with("TestContext")
            {
                kept.extend((methods.iter()).filter_map(|m| m.name.as_str().map(str::to_string)));
            }
        }
        kept.retain(|m| super::context::ON_DEMAND.iter().any(|(d, _)| d == m));
        fn labels(body: &[Stmt], out: &mut Vec<String>) {
            for s in body {
                match s {
                    Stmt::Labeled { label, .. } => out.push(label.clone()),
                    Stmt::Try { body, .. } => labels(body, out),
                    _ => {}
                }
            }
        }
        let mut runner = Vec::new();
        for s in &ast.stmts {
            if let Stmt::FnDecl { body, .. } = s {
                labels(body, &mut runner);
            }
        }
        let on_demand = super::context::ON_DEMAND.iter().filter_map(|(_, l)| *l);
        runner.retain(|l| on_demand.clone().any(|d| d == l));
        runner.sort();
        runner.dedup();
        (kept, runner)
    }

    #[test]
    fn a_context_member_nobody_reads_goes() {
        let none = "import { test } from \"node:test\";\n\
                    test(\"a\", (t) => { console.log(t.name); });\n";
        assert_eq!(context_members("ctx0", none), (vec![], vec![]));
        let after = "import { test } from \"node:test\";\n\
                     test(\"a\", (t) => { t.after(() => {}); });\n";
        assert_eq!(
            context_members("ctx1", after),
            (vec!["after".to_string()], vec!["__after_hooks".to_string()])
        );
        // a block nested in the runner's `try` goes with its member too
        let before = "import { test } from \"node:test\";\n\
                      test(\"a\", (t) => { t.before(() => {}); t.diagnostic(\"d\"); });\n";
        assert_eq!(
            context_members("ctx3", before),
            (
                vec!["diagnostic".to_string(), "before".to_string()],
                vec!["__before_hooks".to_string(), "__diagnostics".to_string()]
            )
        );
        // a tracker read leaves the walk's answer about the context
        let mock = "import { test } from \"node:test\";\n\
                    test(\"a\", (t) => { t.mock.fn(); t.beforeEach((u) => u.name); });\n";
        assert_eq!(
            context_members("ctx2", mock),
            (vec!["beforeEach".to_string()], vec![])
        );
    }

    #[test]
    fn a_context_handed_on_keeps_every_member() {
        let all: Vec<String> = (super::context::ON_DEMAND.iter())
            .map(|(m, _)| m.to_string())
            .collect();
        let mut blocks: Vec<String> = (super::context::ON_DEMAND.iter())
            .filter_map(|(_, l)| l.map(str::to_string))
            .collect();
        blocks.sort();
        let cases = [
            "import { test } from \"node:test\";\ntest(\"a\", (t) => console.log(t));\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => t.after(console.log));\n",
            "import { test } from \"node:test\";\nconst f = (t: any) => t.after(() => {});\ntest(\"a\", f);\n",
            "import { test } from \"node:test\";\ntest(\"a\", function () { this.after(() => {}); });\n",
        ];
        for (i, src) in cases.iter().enumerate() {
            assert_eq!(
                context_members(&format!("esc{i}"), src),
                (all.clone(), blocks.clone()),
                "{src}"
            );
        }
    }

    #[test]
    fn a_program_that_reads_no_mock_links_none() {
        let src = "import { test, it, describe, beforeEach } from \"node:test\";\n\
                   beforeEach((t) => console.log(t.name));\n\
                   describe(\"s\", () => { it(\"a\", () => {}); });\n\
                   test.skip(\"b\", { todo: \"x\" }, () => {});\n\
                   test(`c ${1}`, async (t) => { await t.test(\"d\", (t) => console.log(t.name)); });\n\
                   test(\"e\", function (t) { console.log(t.name, [1].map(function () { return this; })); });\n";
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
            "import { test } from \"node:test\";\ntest(\"a\", function () { this.mock.fn(); });\n",
            "import { test } from \"node:test\";\ntest(\"a\", function () { const f = () => this; f().mock.fn(); });\n",
            "import { beforeEach } from \"node:test\";\nbeforeEach(function () { console.log(this); });\n",
            "import * as nt from \"node:test\";\nconst x = nt;\nconsole.log(x);\n",
            "import { test } from \"node:test\";\ntest.bind(null)(\"a\", (t) => t.mock.fn());\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => t.valueOf().mock.fn());\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => t.valueOf().test(\"b\", (u) => u.mock));\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => console.log(t.hasOwnProperty(\"mock\")));\n",
            "import { test } from \"node:test\";\nconsole.log(test.hasOwnProperty(\"mock\"));\n",
            "import { test } from \"node:test\";\ntest(\"a\", (t) => console.log(t.propertyIsEnumerable(\"mock\")));\n",
            // the namespace a dynamic import settles to holds the export
            "(await import(\"node:test\")).mock.fn();\n",
            "const nt: any = await import(\"node:test\");\nnt.default.mock.fn();\n",
            "const { test } = await import(\"node:test\");\ntest(\"a\", (t: any) => t.mock.fn());\n",
            // the entry's exports are read only by importing it
            "export { mock } from \"node:test\";\nimport * as me from \"./main.ts\";\nme.mock.fn();\n",
            "export * from \"node:test\";\nimport { mock } from \"./main.ts\";\nmock.fn();\n",
        ];
        for (i, src) in cases.iter().enumerate() {
            assert!(keeps_mock(&format!("way{i}"), src), "{src}");
        }
    }

    #[test]
    fn a_program_reading_no_plan_or_assert_links_neither() {
        // what the plan module and `assert` declare, as they land
        let theirs = |n: &str| {
            [
                "planOf",
                "assertFor",
                "__TestPlan",
                "__plans",
                "AssertionError",
                "__op_text",
            ]
            .iter()
            .any(|d| n == *d || n.ends_with(&format!("_{d}")))
        };
        let plain = "import { test } from \"node:test\";\n\
                     test(\"a\", (t) => { t.diagnostic(t.name); });\n";
        let planned = "import { test } from \"node:test\";\n\
                       test(\"a\", (t) => { t.plan(1); t.assert.ok(1); });\n";
        for (tag, src, kept) in [("plan0", plain, false), ("plan1", planned, true)] {
            let ast = linked(tag, src);
            let landed = (ast.stmts.iter()).any(|s| match s {
                Stmt::FnDecl { name, .. }
                | Stmt::LetDecl { name, .. }
                | Stmt::ClassDecl { name, .. } => theirs(name),
                _ => false,
            });
            assert_eq!(landed, kept, "{src}");
            assert_eq!(ast.optional_members.none(), !kept, "{src}");
        }
    }
}
