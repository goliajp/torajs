//! `fetch` read as a value (`const f = fetch`, `typeof fetch`, an
//! argument, `globalThis.fetch`): a function declaration over the
//! kernel a direct `fetch(url)` call lowers to
//! (`ssa_lower_call_bun_runtime`), so a call through the value sends
//! through the same runtime entry, and a build that leaves the
//! network out replaces that entry for both.
//!
//! Gated on the shape: a program that only calls `fetch` gets nothing
//! and keeps its direct calls. A program that declares its own
//! top-level `fetch`, or targets a profile without the host global,
//! gets nothing either.

use std::collections::HashSet;

use super::super::{Ast, Expr, ExprId, toplevel_binds};
use crate::check_type_of_ident::host_names;
use crate::ssa_lower_call_class_synth::fetch::KERNEL;

pub(super) const NAME: &str = "fetch";

const GLOBAL: &str = "globalThis";

/// Some read of `fetch` is not the callee of a call: a bare name, or a
/// member read through the global object the G1 desugar kept.
fn read_as_value(ast: &Ast) -> bool {
    let callees: HashSet<ExprId> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Call { callee, .. } => Some(*callee),
            _ => None,
        })
        .collect();
    (ast.exprs.iter().enumerate()).any(|(i, e)| {
        let read = match e {
            Expr::Ident(n) => n == NAME,
            Expr::Member { obj, name } => {
                name == NAME && matches!(ast.get_expr(*obj), Expr::Ident(g) if g == GLOBAL)
            }
            _ => false,
        };
        read && !callees.contains(&ExprId(i as u32))
    })
}

/// Some read of `fetch` resolves past every scope of the program.
fn read_free(ast: &Ast) -> bool {
    super::reads_through_global_object(ast, NAME)
        || (super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts).iter())
            .any(|n| n == NAME)
}

/// Run only for a program that spells `fetch` (the entry scan of
/// `injected_globals`).
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) {
    if !host_names::available(NAME, host_names::profile(ast))
        || toplevel_binds(ast, NAME)
        || !read_as_value(ast)
        || !read_free(ast)
    {
        return;
    }
    let src = format!(
        "function fetch(input: string): Promise<Response> {{\n  return {KERNEL}(input);\n}}\n"
    );
    // the injected declaration shadows the builtin in the G1 desugar,
    // which then keeps `globalThis.fetch` a read of the runtime object
    let src = if super::reads_through_global_object(ast, NAME) {
        super::with_declared_property(&src, NAME)
    } else {
        super::with_global_property(ast, &src, NAME)
    };
    super::splice_in_front(ast, &src);
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let before = toplevel_binds(&ast, "fetch");
        inject(&mut ast);
        !before && toplevel_binds(&ast, "fetch")
    }

    #[test]
    fn a_value_read_gets_the_function() {
        assert!(injected("const f: any = fetch;"));
        assert!(injected("console.log(typeof fetch);"));
        assert!(injected("function g(h: any) {}\ng(fetch);"));
    }

    #[test]
    fn a_direct_call_alone_gets_nothing() {
        assert!(!injected("fetch(\"http://127.0.0.1:1/\");"));
        assert!(!injected("console.log(\"x\");"));
    }

    #[test]
    fn a_declaration_of_its_own_gets_nothing() {
        assert!(!injected(
            "function fetch(u: string) { return 1; }\nconst f = fetch;"
        ));
        assert!(!injected("function g(fetch: any) { return fetch; }"));
    }
}
