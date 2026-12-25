//! The injected classes as stubs of the hierarchy's unit
//! (`unit_marks::stub`): which programs take them, and what a stub
//! keeps of the class the injection builds.

use std::collections::HashMap;

use super::build::names_error_class;
use crate::ast::ns_alias::walk_stmts;
use crate::ast::unit_marks::stub::{Outcome, init_name};
use crate::ast::unit_marks::{ERROR_UNIT, tags::UnitTags};
use crate::ast::{Ast, Expr, ExprId, Stmt};

/// Whether the injected classes land as stubs: the switch asks for the
/// hierarchy's unit and the program can take it. A program that cannot
/// (`fallback`) is recorded so, and compiles every class from source,
/// as with the switch off.
pub(super) fn decide(ast: &mut Ast) -> bool {
    if ast.units.error_stub().request.is_none() {
        return false;
    }
    let fallback = fallback(ast);
    let stubs = fallback.is_none();
    if let Some(outcome) = fallback {
        ast.units.error_stub_mut().settle(ERROR_UNIT, outcome);
    }
    stubs
}

/// Record that a program taking the stubs needs no class of them.
pub(super) fn unused(ast: &mut Ast, stubs: bool) {
    if stubs {
        ast.units
            .error_stub_mut()
            .settle(ERROR_UNIT, Outcome::Unused);
    }
}

/// Build `Error`, then each of `want_sub` and of `want_data`, and
/// splice them at the front of the program: as stubs, or, compiled
/// whole against the hierarchy's unit (`whole_against_unit`), split by
/// class as the unit is, each statement about a class that the unit's
/// init of it runs moved into the program's init of that class.
pub(super) fn land(ast: &mut Ast, want_sub: &[&str], want_data: &[(&str, &[&str])], stubs: bool) {
    let whole = !stubs && whole_against_unit(ast);
    let mut injected = super::build_hierarchy(ast, want_sub, want_data, !stubs);
    if stubs {
        injected.iter_mut().for_each(strip);
        take(ast, &injected);
    } else if whole {
        for s in &injected {
            if let Stmt::Expr(e) = s {
                ast.units.error_stub_mut().moved.push(*e);
            }
        }
        split(ast, &injected);
    }
    super::splice(ast, injected);
}

/// Why the program cannot take the stubs, when it cannot: it declares
/// a name of the hierarchy at its top level (the injection steps aside
/// for it, and the unit would register its own class under that name),
/// or declares a class that extends a class of the hierarchy (a class
/// of the unit has no layout or constructor the program could build on
/// yet), anywhere: in a function, a method, or an arrow, where a class
/// expression lands too.
fn fallback(ast: &Ast) -> Option<Outcome> {
    if let Some(n) = super::top_level::first(&ast.stmts, &names_error_class) {
        return Some(Outcome::Declares(n.to_string()));
    }
    let arrows = ast.exprs.iter().filter_map(|e| match e {
        Expr::ArrowFn { body, .. } => Some(body.as_slice()),
        _ => None,
    });
    let bodies: Vec<&[Stmt]> = std::iter::once(ast.stmts.as_slice())
        .chain(arrows)
        .collect();
    let aliases = aliases(ast, &bodies);
    let mut extends = None;
    for body in &bodies {
        walk_stmts(body, &mut |s| {
            if let Stmt::ClassDecl {
                parent: Some(p), ..
            } = s
                && let Some(n) = class_named(ast, *p, &aliases)
            {
                extends.get_or_insert(n);
            }
        });
    }
    extends.map(Outcome::Extends)
}

/// The class of the hierarchy `e` reads as it is written: its name, a
/// member of that name (`globalThis.Error`), the last operand of a
/// comma, a cast of one, or a name `aliases` holds.
fn class_named(ast: &Ast, e: ExprId, aliases: &HashMap<String, String>) -> Option<String> {
    match ast.get_expr(e) {
        Expr::Ident(n) if names_error_class(n) => Some(n.clone()),
        Expr::Ident(n) => aliases.get(n).cloned(),
        Expr::Member { name, .. } => names_error_class(name).then(|| name.clone()),
        Expr::Sequence { right, .. } => class_named(ast, *right, aliases),
        Expr::As { expr, .. } => class_named(ast, *expr, aliases),
        _ => None,
    }
}

/// Each name a `let`, `const` or `var` anywhere in `bodies` binds to a
/// class of the hierarchy (`const E = Error`), to the fixed point of one
/// alias naming another. Scopes are not told apart: a name taken for an
/// alias only sends the program to the classes compiled from source.
fn aliases(ast: &Ast, bodies: &[&[Stmt]]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    loop {
        let known = out.len();
        for body in bodies {
            walk_stmts(body, &mut |s| {
                if let Stmt::LetDecl { name, init, .. } = s
                    && !out.contains_key(name)
                    && let Some(c) = class_named(ast, *init, &out)
                {
                    out.insert(name.clone(), c);
                }
            });
        }
        if out.len() == known {
            return out;
        }
    }
}

/// The class `s` declares as its stub: no constructor or static method
/// body, its fields and parameters as they are.
fn strip(s: &mut Stmt) {
    if let Stmt::ClassDecl {
        ctor,
        static_methods,
        ..
    } = s
    {
        if let Some(c) = ctor {
            c.body.clear();
        }
        for m in static_methods {
            m.body.clear();
        }
    }
}

/// Whether the program compiles against the hierarchy's unit as a
/// whole under the opaque mode (`TORAJS_UNIT_TAGS` names it): the
/// injected classes are its entries as they are the stubs'.
fn whole_against_unit(ast: &Ast) -> bool {
    let unit = ast
        .units
        .tags
        .as_deref()
        .map(|t: &UnitTags| t.module.as_str());
    ast.units.opaque && unit == Some(ERROR_UNIT)
}

/// Split the prologue of each class of `injected` into an init of its
/// own, as the hierarchy's unit does, and record each as an entry of
/// the unit: an exported class, its name and its init faces.
fn split(ast: &mut Ast, injected: &[Stmt]) {
    for s in injected {
        if let Stmt::ClassDecl { name, decl_id, .. } = s {
            ast.units.exported.insert(*decl_id);
            ast.units.faces.insert(name.clone());
            ast.units.faces.insert(init_name(name));
            ast.units.error_stub_mut().add_class(name);
        }
    }
}

/// Take the stubs `injected`: the opaque mode, the tags of the units
/// the program links, and each class split as the hierarchy's unit's.
fn take(ast: &mut Ast, injected: &[Stmt]) {
    ast.units.opaque = true;
    let [error, streams] = &ast.units.stubs;
    ast.units.tags = streams.request.clone().or_else(|| error.request.clone());
    split(ast, injected);
    ast.units.error_stub_mut().settle(ERROR_UNIT, Outcome::Stub);
}

#[cfg(test)]
mod tests {
    use super::{Outcome, fallback};

    fn outcome(src: &str) -> Option<Outcome> {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let ast = crate::parser::parse(src, &tokens).expect("parse");
        fallback(&ast)
    }

    fn declares(n: &str) -> Option<Outcome> {
        Some(Outcome::Declares(n.to_string()))
    }

    fn extends(n: &str) -> Option<Outcome> {
        Some(Outcome::Extends(n.to_string()))
    }

    #[test]
    fn a_top_level_declaration_of_a_name_of_the_hierarchy_falls_back() {
        assert_eq!(outcome("class TypeError {}\n"), declares("TypeError"));
        assert_eq!(
            outcome("function RangeError() {}\n"),
            declares("RangeError")
        );
        assert_eq!(outcome("const Error = 1;\n"), declares("Error"));
        assert_eq!(outcome("var URIError = 1;\n"), declares("URIError"));
        assert_eq!(
            outcome("let a = 1, EvalError = 2;\n"),
            declares("EvalError")
        );
        let o = "const o: any = {};\nconst { SyntaxError } = o;\n";
        assert_eq!(outcome(o), declares("SyntaxError"));
        let nested = "function f() { const TypeError = 1; return TypeError; }\nf();\n";
        assert_eq!(outcome(nested), None);
        assert_eq!(outcome("const e = new TypeError(\"m\");\n"), None);
    }

    #[test]
    fn a_class_extending_a_class_of_the_hierarchy_falls_back_wherever_it_is() {
        assert_eq!(outcome("class E extends Error {}\n"), extends("Error"));
        let f = "function f() { class E extends RangeError {} return new E(); }\n";
        assert_eq!(outcome(f), extends("RangeError"));
        let method = "class A { m() { class E extends URIError {} } }\n";
        assert_eq!(outcome(method), extends("URIError"));
        let arrow = "const xs = [1];\nxs.map(() => { class E extends TypeError {} return 1; });\n";
        assert_eq!(outcome(arrow), extends("TypeError"));
        let expr = "const f = () => class extends SyntaxError {};\n";
        assert_eq!(outcome(expr), extends("SyntaxError"));
        assert_eq!(outcome("class A {}\nclass B extends A {}\n"), None);
    }

    #[test]
    fn a_parent_written_through_a_member_a_comma_or_an_alias_falls_back() {
        let member = "class E extends globalThis.Error {}\n";
        assert_eq!(outcome(member), extends("Error"));
        assert_eq!(
            outcome("class E extends (0, TypeError) {}\n"),
            extends("TypeError")
        );
        let alias = "const A = AggregateError;\nconst B = A;\nclass E extends B {}\n";
        assert_eq!(outcome(alias), extends("AggregateError"));
        let other = "const o: any = { Error: class {} };\nclass E extends o.Other {}\n";
        assert_eq!(outcome(other), None);
    }
}
