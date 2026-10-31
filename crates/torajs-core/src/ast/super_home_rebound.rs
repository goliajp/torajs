//! The classes whose parent NAME stops reading the home object's
//! prototype (§13.3.7, `super_home_dynamic`).
//!
//! The static super base is spelled off the parent binding,
//! `<Parent>.prototype` (or `<Parent>` in static context), and read
//! wherever the site sits. The home object's [[Prototype]] was fixed
//! when the class was defined, so the spelling answers it only while
//! the name still reads that class: a body that binds the parent's
//! name again (`const P = 5` in a method of `class C extends P`, or a
//! parameter `m(P)`) reads its own local, and a program that assigns the parent binding
//! later (`let Base = class {}; class C extends Base {}; Base = …`)
//! reads the new value. Such a class takes the runtime base off its
//! own home object instead, in every one of its bodies, so the call
//! and property passes keep one spelling per class.
//!
//! The scan is syntactic and leans to the runtime base: an arrow that
//! binds the name anywhere in the program counts for every class with
//! that parent.

use super::desugar_classes_super::ClassIndexEntry;
use super::desugar_generators_alpha::rebinds_in_stmt;
use super::{Ast, Expr, Param, StaticInit, Stmt};

/// The class names whose super base has to be read off the home object.
///
/// Plain vectors, not hash sets: every `RandomState` a pass creates
/// moves the keys of each hash table the compiler builds after it, so
/// a program without a derived class has to leave that sequence alone.
pub(super) fn classes_with_rebound_parent(
    ast: &Ast,
    class_index: &[ClassIndexEntry],
) -> Vec<String> {
    let mut parents: Vec<&str> = class_index.iter().filter_map(|e| e.3.as_deref()).collect();
    if parents.is_empty() {
        return Vec::new();
    }
    parents.sort_unstable();
    parents.dedup();
    let rebound = names_rebound_in_arena(ast, &parents);
    let mut out = Vec::new();
    for (_, cname, _, parent, _, static_inits, ctor, methods, static_methods, _) in class_index {
        let Some(p) = parent.as_deref() else {
            continue;
        };
        let rebinds = |params: &[Param], body: &[Stmt]| {
            params.iter().any(|q| q.name == p) || body.iter().any(|s| rebinds_in_stmt(s, p))
        };
        let bodies_rebind = ctor.as_ref().is_some_and(|c| rebinds(&c.params, &c.body))
            || methods.iter().any(|m| rebinds(&m.params, &m.body))
            || static_methods.iter().any(|m| rebinds(&m.params, &m.body))
            || static_inits.iter().any(|si| match si {
                StaticInit::Block(stmts) => rebinds(&[], stmts),
                StaticInit::Field(_) => false,
            });
        if bodies_rebind || rebound.contains(&p) {
            out.push(cname.clone());
        }
    }
    out
}

/// The `names` (sorted, distinct) that are an assignment / update
/// target or that an arrow binds, in one walk of the arena.
fn names_rebound_in_arena<'n>(ast: &Ast, names: &[&'n str]) -> Vec<&'n str> {
    let mut out: Vec<&'n str> = Vec::new();
    let mut add = |n: &'n str| {
        if !out.contains(&n) {
            out.push(n);
        }
    };
    for e in &ast.exprs {
        match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
                if let Expr::Ident(n) = ast.get_expr(*target)
                    && let Ok(i) = names.binary_search(&n.as_str())
                {
                    add(names[i]);
                }
            }
            Expr::ArrowFn { params, body, .. } => {
                for &n in names {
                    if params.iter().any(|p| p.name == n)
                        || body.iter().any(|s| rebinds_in_stmt(s, n))
                    {
                        add(n);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokenize;
    use crate::parser::parse;

    fn rebound(src: &str, name: &str) -> bool {
        let toks = tokenize(src).expect("lex");
        let ast = parse(src, &toks).expect("parse");
        names_rebound_in_arena(&ast, &[name]).contains(&name)
    }

    #[test]
    fn a_reassigned_binding_is_rebound() {
        assert!(rebound("let P: any = 1\nP = 2\n", "P"));
        assert!(rebound("let P = 1\nP++\n", "P"));
    }

    #[test]
    fn an_arrow_parameter_rebinds() {
        assert!(rebound("const f = (P: number) => P\n", "P"));
    }

    #[test]
    fn a_bare_for_of_head_rebinds() {
        assert!(rebound("let P: any = 1\nfor (P of [2, 3]) {}\n", "P"));
        assert!(rebound("let P: any = 1\nfor (P in { a: 1 }) {}\n", "P"));
    }

    #[test]
    fn a_destructuring_assignment_rebinds() {
        assert!(rebound("let P: any = 1\n;[P] = [2]\n", "P"));
        assert!(rebound("let P: any = 1\n;({ P } = { P: 2 })\n", "P"));
        assert!(rebound("let P: any = 1\n;({ q: P } = { q: 2 })\n", "P"));
    }

    #[test]
    fn a_member_write_does_not_rebind() {
        assert!(!rebound(
            "class P {}\n(P as any).x = 1\nconsole.log(P)\n",
            "P"
        ));
    }
}
