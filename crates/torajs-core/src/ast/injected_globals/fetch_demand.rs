//! Whether a program's use of `fetch` lets it get the lean family: a
//! `fetch` of the input alone, a `Response` that only `fetch` builds,
//! and a `Headers` that only a response's headers are. Read off the
//! program as written, before anything is injected.
//!
//! The lean family leaves out what such a program cannot reach: the
//! `RequestInit` conversion, the constructors' `init` conversions, the
//! statics, the attributes' enumerability and the members only a
//! program that names them can call (`json`, `clone`, `forEach` and the
//! iterators), and of the other members has those the program spells
//! (`Headers`' `append`, which `fetch` calls, always). A program
//! qualifies when
//! - every `fetch` it spells is the callee of a call with one argument
//!   that is not spread, or with an object literal `init` as well, which
//!   the typed request helper takes once checked
//!   ([`super::fetch_init`]; one it does not take asks for the helper
//!   that converts any `init`, and the program compiles again with the
//!   full family), and nothing reads or writes `fetch` another way;
//! - it never spells `Response`, `Headers` or `Request`, so no object of
//!   the family is made but by `fetch`, and no static is read;
//! - it spells none of the left-out members, as a member name or as a
//!   string, and none of the names that reach members without spelling
//!   them (reflection, the prototype, the constructor, `for`-`in`);
//! - every computed member key is a literal, so no key built at run
//!   time names a left-out member;
//! - it iterates nothing (`for`-`of`, a spread, `yield*`) when it reads
//!   some object's `headers`.
//!
//! The `finally` helper, injected ahead of this scan, is not the
//! program's: its reads are left out.

use std::collections::HashSet;

use super::super::desugar_with::walk::{expr_children, stmt_children_ref, stmt_exprs};
use super::super::{Ast, Expr, ExprId, Stmt};

/// The family's names: spelling one makes or reads an object of it.
const FAMILY: [&str; 3] = ["Response", "Headers", "Request"];

/// The members the lean family leaves out, and the names that reach a
/// member without spelling it.
const UNREACHED: [&str; 24] = [
    "json",
    "clone",
    "forEach",
    "entries",
    "keys",
    "values",
    "constructor",
    "prototype",
    "__proto__",
    "__forinKeys",
    "Reflect",
    "Proxy",
    "eval",
    "Function",
    "globalThis",
    "getOwnPropertyDescriptor",
    "getOwnPropertyDescriptors",
    "getOwnPropertyNames",
    "getPrototypeOf",
    "setPrototypeOf",
    "propertyIsEnumerable",
    "defineProperty",
    "fromEntries",
    "toStringTag",
];

/// The functions of the `finally` helper, injected ahead of this scan
/// for a program that spells `finally`: its species check reads the
/// `constructor` of a handler's result, which it only compares.
const FINALLY_HELPERS: [&str; 3] = [
    "__promise_resolve_with",
    "__promise_finally_via_then",
    "__promise_finally_resettle",
];

/// A program that qualifies for the lean family: the member names it
/// spells, as a member read or as a string, which are the only members
/// of the family it can reach.
pub(super) struct Lean {
    names: HashSet<String>,
}

impl Lean {
    /// The program spells `name`.
    pub(super) fn spells(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

/// The program qualifies for the lean family (see the module doc).
pub(super) fn lean(ast: &Ast) -> Option<Lean> {
    // a call the check sent to the helper that converts an `init`
    if (ast.generator_twin_requests).contains(super::fetch_direct::ANY_REQUEST) {
        return None;
    }
    let reaches = |n: &str| FAMILY.contains(&n) || UNREACHED.contains(&n);
    let helper = helper_exprs(ast);
    let mut names = HashSet::new();
    let mut fetch_reads = 0usize;
    let mut fetch_calls = 0usize;
    for (i, e) in ast.exprs.iter().enumerate() {
        if helper.contains(&ExprId(i as u32)) {
            continue;
        }
        let name = match e {
            Expr::Ident(n) if n == super::inject_fetch::NAME => {
                fetch_reads += 1;
                continue;
            }
            Expr::Ident(n) | Expr::New { class_name: n, .. } if reaches(n) => return None,
            Expr::Member { name, .. } | Expr::OptChain { name, .. } => name.as_str(),
            Expr::String(s) => s.as_wtf8().as_str().unwrap_or(""),
            Expr::Index { index, .. } | Expr::OptIndex { index, .. }
                if !matches!(ast.get_expr(*index), Expr::String(_) | Expr::Number(_)) =>
            {
                return None;
            }
            Expr::Call { callee, args } => {
                let is_fetch = matches!(ast.get_expr(*callee), Expr::Ident(n) if n == super::inject_fetch::NAME);
                if is_fetch {
                    let input =
                        args.len() == 1 && !matches!(ast.get_expr(args[0]), Expr::Spread { .. });
                    if !input && !super::fetch_init::literal_call(ast, args) {
                        return None;
                    }
                    fetch_calls += 1;
                }
                continue;
            }
            _ => continue,
        };
        if reaches(name) || name == super::inject_fetch::NAME {
            return None;
        }
        names.insert(name.to_string());
    }
    let lean = Lean { names };
    (fetch_reads == fetch_calls && !(lean.spells("headers") && iterates(ast))).then_some(lean)
}

/// The nodes of the `finally` helper's functions.
fn helper_exprs(ast: &Ast) -> HashSet<ExprId> {
    let mut out = HashSet::new();
    let mut stmts: Vec<&Stmt> = (ast.stmts.iter())
        .filter(
            |s| matches!(s, Stmt::FnDecl { name, .. } if FINALLY_HELPERS.contains(&name.as_str())),
        )
        .collect();
    let mut exprs: Vec<ExprId> = Vec::new();
    while !stmts.is_empty() || !exprs.is_empty() {
        while let Some(s) = stmts.pop() {
            if let Stmt::FnDecl { body, .. } = s {
                stmts.extend(body.iter());
            }
            exprs.extend(stmt_exprs(s));
            stmts.extend(stmt_children_ref(s));
        }
        while let Some(e) = exprs.pop() {
            if !out.insert(e) {
                continue;
            }
            if let Expr::ArrowFn { body, .. } = ast.get_expr(e) {
                stmts.extend(body.iter());
            }
            exprs.extend(expr_children(ast, e));
        }
    }
    out
}

/// Some `for`-`of`, spread or delegating `yield*` is in the program.
fn iterates(ast: &Ast) -> bool {
    if (ast.exprs.iter()).any(|e| matches!(e, Expr::Spread { .. })) {
        return true;
    }
    let arrow_bodies = ast.exprs.iter().filter_map(|e| match e {
        Expr::ArrowFn { body, .. } => Some(body),
        _ => None,
    });
    let mut stack: Vec<&Stmt> = ast.stmts.iter().chain(arrow_bodies.flatten()).collect();
    while let Some(s) = stack.pop() {
        if matches!(s, Stmt::ForOf { .. } | Stmt::ForOfSplitIter { .. }) {
            return true;
        }
        if let Stmt::FnDecl { body, .. } = s {
            stack.extend(body.iter());
        }
        stack.extend(stmt_children_ref(s));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::lean;
    use crate::{lexer, parser};

    fn of(src: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        lean(&parser::parse(src, &tokens).expect("parses")).is_some()
    }

    #[test]
    fn a_fetch_of_the_input_alone_is_lean() {
        assert!(of("fetch(\"u\").then((r) => console.log(r.status, r.ok));"));
        assert!(of(
            "async function m() {\n  const r = await fetch(\"u\");\n  console.log(await r.text(), r.headers.get(\"a\"));\n}\nm();"
        ));
        assert!(of("const xs = [1];\nconsole.log(xs[0]);\nfetch(\"u\");"));
    }

    #[test]
    fn an_init_a_value_read_or_a_family_name_is_not() {
        assert!(of("fetch(\"u\", { method: \"POST\" });"));
        assert!(!of("const i: any = {};\nfetch(\"u\", i);"));
        assert!(!of("const f: any = fetch;\nf(\"u\");"));
        assert!(!of("globalThis.fetch = (u: any) => 1;\nfetch(\"u\");"));
        assert!(!of("fetch(\"u\").then((r) => r instanceof Response);"));
        assert!(!of("new Headers();\nfetch(\"u\");"));
    }

    #[test]
    fn a_left_out_member_or_a_reach_around_is_not() {
        assert!(!of("fetch(\"u\").then((r) => r.json());"));
        assert!(!of("fetch(\"u\").then((r: any) => r[\"clone\"]());"));
        assert!(!of(
            "const k = \"a\";\nconst o: any = {};\nconsole.log(o[k]);\nfetch(\"u\");"
        ));
        assert!(!of("fetch(\"u\").then((r) => { for (const k in r) {} });"));
        assert!(!of("fetch(\"u\").then((r) => r.constructor);"));
    }

    #[test]
    fn the_finally_helper_reaches_nothing() {
        let src = "fetch(\"u\").catch(() => undefined).finally(() => console.log(1));";
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast = parser::parse(src, &tokens).expect("parses");
        crate::ast::inject_promise_finally(&mut ast);
        assert!(lean(&ast).is_some_and(|l| l.spells("catch") && !l.spells("constructor")));
    }

    #[test]
    fn iterating_beside_a_headers_read_is_not() {
        assert!(!of(
            "fetch(\"u\").then((r) => { for (const p of r.headers as any) {} });"
        ));
        assert!(of(
            "const xs = [1];\nconsole.log(xs[0]);\nfetch(\"u\").then((r) => r.status);"
        ));
    }
}
