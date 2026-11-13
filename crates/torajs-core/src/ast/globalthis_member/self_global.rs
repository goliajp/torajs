//! `self`, the global object under the name WinterTC's common API gives
//! it (HTML `WindowOrWorkerGlobalScope.self`; bun has it, Node does
//! not): a read of `self` that no declaration of the program reaches
//! becomes `globalThis`, so every later pass sees the one spelling of
//! the global object it already handles (`self.setTimeout` is then a
//! G1 member read, `typeof self` the global name table's answer).
//!
//! The program keeps its own `self` wherever a declaration of it is in
//! scope (`globalthis_member_scope`). Nothing is rewritten when the
//! program writes or deletes `self` somewhere (that program treats the
//! name as a variable of its own, which a sloppy script's implicit
//! global gives it), declares a class named `self` (a nested class is
//! hoisted to the top level, where it would capture every bare read),
//! or binds `globalThis` (the object could then be the program's).
//!
//! Runs in the prelude after the eval inline and the `with` desugar,
//! whose rewrites can bring in or reroute a read of `self`, and before
//! the web-global injection, which looks for `globalThis.<name>` reads.

use std::collections::HashSet;

use super::super::globalthis_member_scope::take_census;
use super::super::{Ast, Expr, ExprId};
use super::{binds_anywhere, class_names};

const SELF: &str = "self";
const GLOBAL: &str = "globalThis";

pub fn rewrite_self_reads(ast: &mut Ast) {
    if !(ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == SELF))
        || binds_anywhere(ast, GLOBAL)
    {
        return;
    }
    for e in free_reads(ast, SELF) {
        ast.exprs[e.0 as usize] = Expr::Ident(GLOBAL.to_string());
    }
}

/// The reads of the global `name` that no declaration of the program
/// reaches, by the census of `globalthis_member_scope`. None when the
/// program writes or deletes the name somewhere (it then treats the
/// name as a variable of its own) or declares a class of that name (a
/// nested class is hoisted to the top level, where it would capture
/// every bare read).
///
/// Modules share one flat top level, so another module's declaration
/// of the name looks like it reaches every read. A read the module
/// resolver marked as naming another module's declaration
/// (`Ast::module_foreign_reads`) has no binding in its own module
/// (§16.2.1.6) and reaches the global object: it is free whatever the
/// rest of the program does with the name, and its mark is dropped
/// here, since the caller rewrites it or lowers it as the global.
pub(in crate::ast) fn free_reads(ast: &mut Ast, name: &str) -> Vec<ExprId> {
    let (foreign, sites): (Vec<ExprId>, Vec<ExprId>) = (ast.exprs.iter().enumerate())
        .filter(|(_, e)| matches!(e, Expr::Ident(n) if n == name))
        .map(|(i, _)| ExprId(i as u32))
        .partition(|e| ast.module_foreign_reads.contains(e));
    let foreign: Vec<ExprId> = (foreign.iter())
        .filter(|e| !written(ast, std::slice::from_ref(*e)))
        .copied()
        .collect();
    let mut reads = own_free_reads(ast, name, sites);
    for e in &foreign {
        ast.module_foreign_reads.remove(e);
    }
    reads.extend(foreign);
    reads
}

fn own_free_reads(ast: &Ast, name: &str, sites: Vec<ExprId>) -> Vec<ExprId> {
    if sites.is_empty() || written(ast, &sites) {
        return Vec::new();
    }
    if !binds_anywhere(ast, name) {
        return sites;
    }
    let watch = HashSet::from([name.to_string()]);
    if !class_names(ast, &watch).is_empty() {
        return Vec::new();
    }
    let census = take_census(ast, &watch, &HashSet::new());
    let own = census.user_refs.get(name);
    // a read the walk did not reach (a side-table root) may be the
    // program's own: the program declares the name somewhere
    (sites.into_iter())
        .filter(|e| census.reached_refs.contains(e) && !own.is_some_and(|o| o.contains(e)))
        .collect()
}

/// One of `sites` is the target of an assignment, an increment or a
/// `delete`.
fn written(ast: &Ast, sites: &[ExprId]) -> bool {
    ast.exprs.iter().any(|e| match e {
        Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => sites.contains(target),
        Expr::Delete { expr } => sites.contains(expr),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::rewrite_self_reads;
    use crate::ast::{Ast, Expr};
    use crate::{lexer, parser};

    /// How many `self` and `globalThis` reads the program holds after the
    /// pass.
    fn after(src: &str) -> (usize, usize) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        rewrite_self_reads(&mut ast);
        let count = |name: &str| {
            (ast.exprs.iter())
                .filter(|e| matches!(e, Expr::Ident(n) if n == name))
                .count()
        };
        (count("self"), count("globalThis"))
    }

    #[test]
    fn a_free_read_is_the_global_object() {
        assert_eq!(
            after("console.log(self === globalThis, typeof self);\n"),
            (0, 3)
        );
        assert_eq!(after("self.setTimeout(() => {}, 0);\n"), (0, 1));
    }

    #[test]
    fn a_declaration_in_scope_keeps_its_own() {
        assert_eq!(
            after("const self = { a: 1 };\nconsole.log(self.a);\n"),
            (1, 0)
        );
        let src = "function f(self: number) { return self; }\nconsole.log(f(1), typeof self);\n";
        assert_eq!(after(src), (1, 1));
    }

    #[test]
    fn a_write_or_a_global_binding_leaves_every_read() {
        assert_eq!(after("self = 1;\nconsole.log(self);\n"), (2, 0));
        assert_eq!(after("const globalThis = 1;\nconsole.log(self);\n"), (1, 0));
        assert_eq!(after("class self {}\nconsole.log(self);\n"), (1, 0));
    }
}
