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
//!
//! A program that writes `fetch` through the global object
//! (`globalThis.fetch = mock`) gets the function as the global
//! object's property alone, no binding: every read and call of the
//! bare name then goes through the object (the global's stand-down
//! lane), so the call reaches whatever was written last, as in bun,
//! where the name is a global property. A bare `fetch = mock` in a
//! program that binds no `fetch` of its own anywhere writes that same
//! property (§9.1.1.4.5), and is rewritten to say so first.
//!
//! Request options are not implemented: a call that passes any
//! rejects with a TypeError saying so, rather than sending a request
//! other than the one asked for.

use std::collections::HashSet;

use super::super::{Ast, Expr, ExprId, toplevel_binds};
use super::DECLARE;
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

/// Some assignment or delete writes `fetch` as a property of the
/// global object.
pub(in crate::ast) fn written(ast: &Ast) -> bool {
    let names_fetch = |t: ExprId| match ast.get_expr(t) {
        Expr::Member { obj, name } => name == NAME && global_object(ast, *obj),
        Expr::Index { obj, index } => {
            matches!(ast.get_expr(*index), Expr::String(s) if s.as_str() == Some(NAME))
                && global_object(ast, *obj)
        }
        _ => false,
    };
    (ast.exprs.iter()).any(|e| match e {
        Expr::Assign { target, .. } => names_fetch(*target),
        Expr::Delete { expr } => names_fetch(*expr),
        _ => false,
    })
}

/// `globalThis`, through any `as` layers.
fn global_object(ast: &Ast, mut e: ExprId) -> bool {
    while let Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    matches!(ast.get_expr(e), Expr::Ident(g) if g == GLOBAL)
}

/// Rewrites each bare `fetch = v` to `globalThis.fetch = v` when no
/// binding named `fetch` is declared anywhere in the program, so the
/// name can only resolve to the global object's property.
fn retarget_bare_writes(ast: &mut Ast) {
    let targets: Vec<ExprId> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Assign { target, .. } => Some(*target),
            _ => None,
        })
        .filter(|t| matches!(ast.get_expr(*t), Expr::Ident(n) if n == NAME))
        .collect();
    if targets.is_empty() || declares_fetch(ast) {
        return;
    }
    for t in targets {
        let obj = ast.add_expr(Expr::Ident(GLOBAL.to_string()));
        ast.exprs[t.0 as usize] = Expr::Member {
            obj,
            name: NAME.to_string(),
        };
    }
}

/// Some declaration, parameter or function-expression name anywhere in
/// the program is `fetch`.
fn declares_fetch(ast: &Ast) -> bool {
    let mut declared = HashSet::new();
    super::super::delete_bare_name::collect_declared_names(&ast.stmts, &mut declared);
    for e in &ast.exprs {
        if let Expr::ArrowFn { params, body, .. } = e {
            declared.extend(params.iter().map(|p| p.name.clone()));
            super::super::delete_bare_name::collect_declared_names(body, &mut declared);
        }
    }
    declared.contains(NAME) || ast.fn_expr_self_names.values().any(|n| n == NAME)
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
    retarget_bare_writes(ast);
    let function = format!(
        "function fetch(input: string, init: any = undefined): Promise<Response> {{\n  \
         if (init !== undefined) {{\n    \
         return Promise.reject(new TypeError(\"fetch options are not supported yet\"));\n  \
         }}\n  return {KERNEL}(input);\n}}"
    );
    let src = if written(ast) {
        format!("{DECLARE}(\"{NAME}\", {function});\n")
    } else if super::reads_through_global_object(ast, NAME) {
        // the injected declaration shadows the builtin in the G1
        // desugar, which then keeps `globalThis.fetch` a read of the
        // runtime object
        super::with_declared_property(&format!("{function}\n"), NAME)
    } else {
        super::with_global_property(ast, &format!("{function}\n"), NAME)
    };
    super::splice_in_front(ast, &src);
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, Expr, toplevel_binds};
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

    fn parsed(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        parser::parse(src, &tokens).expect("parses")
    }

    /// The program's `fetch = …` targets that are global-object member
    /// writes after the injection.
    fn member_writes(ast: &Ast) -> usize {
        (ast.exprs.iter())
            .filter(|e| match e {
                Expr::Assign { target, .. } => {
                    matches!(ast.get_expr(*target), Expr::Member { name, .. } if name == "fetch")
                }
                _ => false,
            })
            .count()
    }

    #[test]
    fn a_write_gets_the_global_property_alone() {
        for src in [
            "globalThis.fetch = 1 as any;\nfetch(\"u\");",
            "function g(m: any) { fetch = m; }\nfetch(\"u\");",
        ] {
            let mut ast = parsed(src);
            inject(&mut ast);
            assert!(!toplevel_binds(&ast, "fetch"), "{src}");
            assert!(super::written(&ast), "{src}");
            assert_eq!(member_writes(&ast), 1, "{src}");
        }
    }

    #[test]
    fn a_bare_write_beside_a_binding_of_its_own_stays_bare() {
        let src = "function g(fetch: any) { fetch = 1; }\nconst f: any = fetch;";
        let mut ast = parsed(src);
        inject(&mut ast);
        assert!(toplevel_binds(&ast, "fetch"));
        assert_eq!(member_writes(&ast), 0);
    }
}
