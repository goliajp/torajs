//! Whether a program's `fetch` calls answer the native `Response` cell
//! (`torajs_abi::response`) rather than the injected class, with nothing
//! injected ([`native`]): every call is direct with the input alone, the
//! check asked for no helper of an input that is not a string, the
//! program names neither `Response` nor `Request`, and every response
//! is only ever read through the members the cell carries, so the
//! program can tell the cell from the class in no way. Read off the
//! program as written.
//!
//! A response stays contained when the promise `fetch` answers is
//! - awaited, and the response is read at once (`(await fetch(u)).ok`),
//!   discarded, or bound by a declaration whose name every read of
//!   which reads a member;
//! - the receiver of `then` whose fulfil handler is an arrow function
//!   whose parameter every read of which reads a member, or whose
//!   handler takes none;
//! - the receiver of `catch` or `finally` whose result stays contained
//!   in turn;
//! - discarded.
//!
//! A binding of a response (a declaration or a handler's parameter)
//! carries no annotation, or `any`: under any other type the checker
//! holds the value to that type (`const r: { status: number } = …`),
//! which the class answers and the cell does not.
//!
//! A member read is one of the attributes the cell carries or a call of
//! `text()` with no argument. Anything else (a response passed on,
//! converted, printed, stored, returned or reached another way) leaves
//! the program with the class. A name is judged by every read of it in
//! the program, whatever scope declares it.

use std::collections::{HashMap, HashSet};

use super::super::desugar_with::walk::{expr_children, stmt_children_ref};
use super::super::{Ast, Expr, ExprId, Stmt};
use crate::ast::type_ann::kw;

/// The attributes the native cell carries.
const ATTRIBUTES: [&str; 7] = [
    "status",
    "ok",
    "statusText",
    "url",
    "redirected",
    "type",
    "bodyUsed",
];

struct Uses<'a> {
    ast: &'a Ast,
    parent: HashMap<ExprId, ExprId>,
    /// A declaration's initializer, by the name it binds.
    declared: HashMap<ExprId, &'a str>,
    /// The expressions a statement evaluates and drops.
    discarded: HashSet<ExprId>,
}

/// The names of the family that make or test a response other than by
/// `fetch`.
const FAMILY: [&str; 2] = ["Response", "Request"];

/// The program's `fetch` calls answer the native cell (see the module
/// doc); `direct` is its direct-call shape, when it has one.
pub(super) fn native(ast: &Ast, direct: Option<&super::fetch_direct::Direct>) -> bool {
    let family = |e: &Expr| match e {
        Expr::Ident(n) | Expr::New { class_name: n, .. } => FAMILY.contains(&n.as_str()),
        Expr::String(s) => s.as_wtf8().as_str().is_some_and(|s| FAMILY.contains(&s)),
        _ => false,
    };
    direct.is_some_and(|d| !d.with_init)
        && !(ast.recompile_requests).contains(super::fetch_direct::ANY_INPUT_REQUEST)
        && !ast.exprs.iter().any(family)
        && contained(ast)
}

/// Every `fetch` call's response stays contained (see the module doc).
fn contained(ast: &Ast) -> bool {
    let uses = Uses::of(ast);
    (ast.exprs.iter().enumerate()).all(|(i, e)| match e {
        Expr::Call { callee, args }
            if matches!(ast.get_expr(*callee), Expr::Ident(n) if n == super::inject_fetch::NAME) =>
        {
            // the cell's kernel takes the input alone
            args.len() == 1 && uses.promise(ExprId(i as u32))
        }
        _ => true,
    })
}

impl<'a> Uses<'a> {
    fn of(ast: &'a Ast) -> Self {
        let mut parent = HashMap::new();
        for i in 0..ast.exprs.len() {
            let e = ExprId(i as u32);
            for c in expr_children(ast, e) {
                parent.insert(c, e);
            }
        }
        let (mut declared, mut discarded) = (HashMap::new(), HashSet::new());
        let arrow_bodies = ast.exprs.iter().filter_map(|e| match e {
            Expr::ArrowFn { body, .. } => Some(body),
            _ => None,
        });
        let mut stack: Vec<&Stmt> = ast.stmts.iter().chain(arrow_bodies.flatten()).collect();
        while let Some(s) = stack.pop() {
            match s {
                Stmt::LetDecl {
                    name,
                    init,
                    type_ann,
                    ..
                } if untyped(type_ann) => {
                    declared.insert(*init, name.as_str());
                }
                Stmt::Expr(e) => {
                    discarded.insert(*e);
                }
                Stmt::FnDecl { body, .. } => stack.extend(body.iter()),
                _ => {}
            }
            stack.extend(stmt_children_ref(s));
        }
        Uses {
            ast,
            parent,
            declared,
            discarded,
        }
    }

    /// `e`, a promise of a response, is used only as the module doc
    /// says.
    fn promise(&self, e: ExprId) -> bool {
        let Some(&p) = self.parent.get(&e) else {
            return self.discarded.contains(&e);
        };
        let Expr::Member { obj, name } = self.ast.get_expr(p) else {
            return false;
        };
        if *obj != e {
            return false;
        }
        if self.ast.await_value_reads.contains(&p) {
            return self.response(p, true);
        }
        let call = match self.parent.get(&p).map(|&c| (c, self.ast.get_expr(c))) {
            Some((c, Expr::Call { callee, args })) if *callee == p => (c, args),
            _ => return false,
        };
        match name.as_str() {
            "then" => match call.1.first().map(|&h| self.ast.get_expr(h)) {
                Some(Expr::ArrowFn { params, .. }) => params
                    .first()
                    .is_none_or(|r| untyped(&r.type_ann) && self.name_reads(&r.name)),
                _ => false,
            },
            "catch" | "finally" => self.promise(call.0),
            _ => false,
        }
    }

    /// `e`, a response, is read only through a member, or dropped, or
    /// (with `bind`) bound by a declaration whose name is.
    fn response(&self, e: ExprId, bind: bool) -> bool {
        let Some(&p) = self.parent.get(&e) else {
            return self.discarded.contains(&e)
                || (bind && self.declared.get(&e).is_some_and(|n| self.name_reads(n)));
        };
        match self.ast.get_expr(p) {
            Expr::Member { obj, name } if *obj == e => {
                ATTRIBUTES.contains(&name.as_str())
                    || (name == "text"
                        && matches!(self.parent.get(&p).map(|&c| self.ast.get_expr(c)),
                            Some(Expr::Call { callee, args }) if *callee == p && args.is_empty()))
            }
            _ => false,
        }
    }

    /// Every read of `name` in the program reads a member.
    fn name_reads(&self, name: &str) -> bool {
        (self.ast.exprs.iter().enumerate()).all(|(i, e)| match e {
            Expr::Ident(n) if n == name => self.response(ExprId(i as u32), false),
            _ => true,
        })
    }
}

/// A binding with no annotation, or `any`.
fn untyped(ann: &Option<String>) -> bool {
    ann.as_deref().is_none_or(kw::is_any)
}

#[cfg(test)]
mod tests {
    use super::{contained, native};
    use crate::ast::injected_globals::fetch_direct::direct;
    use crate::{lexer, parser};

    fn of(src: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        contained(&parser::parse(src, &tokens).expect("parses"))
    }

    fn native_of(src: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        let ast = parser::parse(src, &tokens).expect("parses");
        native(&ast, direct(&ast).as_ref())
    }

    #[test]
    fn a_direct_input_alone_read_through_members_is_native() {
        assert!(native_of(
            "fetch(\"u\").then((r) => console.log(r.status, r.ok));"
        ));
        assert!(native_of(
            "const o: any = {};\nconsole.log(o[\"k\"], o.headers);\nfetch(\"u\").then((r) => r.status);"
        ));
        assert!(!native_of("fetch(\"u\", { method: \"POST\" });"));
        assert!(!native_of("const f: any = fetch;\nf(\"u\");"));
        assert!(!native_of(
            "fetch(\"u\").then((r) => r instanceof Response);"
        ));
        assert!(!native_of(
            "console.log(\"Response\");\nfetch(\"u\").then((r) => r.ok);"
        ));
        assert!(!native_of("fetch(\"u\").then((r) => r.headers);"));
    }

    #[test]
    fn the_fixture_shapes_are_native() {
        // fetch-native-001's own forms: inside a function, a handler that
        // takes `any`, and a second read through text()'s two handlers
        assert!(native_of(
            "async function probe(url: string): Promise<void> {
  const r = await fetch(url);
  console.log(r.status, r.ok, r.statusText, r.url === url, r.redirected, r.type);
  console.log(r.bodyUsed, await r.text(), r.bodyUsed);
  await r.text().then(
    (t) => console.log(\"read twice\", t),
    (e) => console.log(\"read twice\", e.name, e.message),
  );
  await fetch(url).then(async (x: any) => {
    console.log(x.status, x.bodyUsed);
    console.log(await x.text(), x.bodyUsed);
    await x.text().catch((e: any) => console.log(\"any read twice\", e.name));
  });
}
probe(\"u\");"
        ));
        assert!(native_of(
            "async function f(): Promise<void> {\n  const r: any = await fetch(\"u\");\n  console.log(r.ok);\n}\nf();"
        ));
    }

    #[test]
    fn a_binding_typed_otherwise_is_not() {
        assert!(!of(
            "const r: { status: number } = await fetch(\"u\");\nconsole.log(r.status);"
        ));
        assert!(!of(
            "fetch(\"u\").then((r: { ok: boolean }) => console.log(r.ok));"
        ));
        assert!(of("fetch(\"u\").then((r: any) => console.log(r.ok));"));
    }

    #[test]
    fn member_reads_are_contained() {
        assert!(of(
            "const r = await fetch(\"u\");\nconsole.log(r.status, await r.text());"
        ));
        assert!(of("fetch(\"u\").then((r) => console.log(r.ok, r.url));"));
        assert!(of("console.log((await fetch(\"u\")).statusText);"));
        assert!(of(
            "await fetch(\"u\").catch(() => undefined).finally(() => 1);"
        ));
        assert!(of("fetch(\"u\").then(() => 1);"));
    }

    #[test]
    fn a_response_that_escapes_is_not() {
        assert!(!of("const r = await fetch(\"u\");\nconsole.log(r);"));
        assert!(!of(
            "const r = await fetch(\"u\");\nconsole.log(String(r));"
        ));
        assert!(!of("const r: any = await fetch(\"u\");\nconst s = r;"));
        assert!(!of("fetch(\"u\").then((r) => r);"));
        assert!(!of("const p = fetch(\"u\");"));
        assert!(!of("const r = await fetch(\"u\");\nconst t = r.text;"));
        assert!(!of(
            "const r = await fetch(\"u\");\nconsole.log(r.text(1));"
        ));
        assert!(!of("function g() { return fetch(\"u\"); }"));
    }
}
