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
//! where the name is a global property. A bare `fetch = mock` that no
//! enclosing scope binds a `fetch` for writes that same property
//! (§9.1.1.4.5), and is rewritten to say so first. So do
//! `Object.defineProperty(globalThis, "fetch", …)`,
//! `Object.assign(globalThis, { fetch })` and
//! `Object.defineProperties(globalThis, { fetch: … })`, which write
//! it with no read of the name: the write alone brings the function.
//! The spellings the write scan leaves out are listed on
//! `builtin_proto_shadow::hooks::scan_global_writes`.
//!
//! Request options are not implemented: a call that passes any
//! rejects with a TypeError saying so, rather than sending a request
//! other than the one asked for.

use std::collections::HashSet;

use super::super::free_vars_write::unbound_sites;
use super::super::{Ast, Expr, ExprId, Stmt, toplevel_binds};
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

/// Some assignment, delete or `Object.defineProperty` writes `fetch`
/// as a property of the global object: the same scan that stands the
/// bare reads down onto the object.
pub(in crate::ast) fn written(ast: &Ast) -> bool {
    crate::builtin_proto_shadow::writes_global_object_property(ast, NAME)
}

/// Rewrites each bare `fetch = v` whose `fetch` no enclosing scope
/// binds to `globalThis.fetch = v`: with no top-level binding of the
/// name, that write can only reach the global object's property. A
/// write inside a scope that binds its own `fetch` stays as written.
fn retarget_bare_writes(ast: &mut Ast) {
    let bare = |ast: &Ast, t: ExprId| matches!(ast.get_expr(t), Expr::Ident(n) if n == NAME);
    let targets: Vec<ExprId> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Assign { target, .. } if bare(ast, *target) => Some(*target),
            _ => None,
        })
        .collect();
    if targets.is_empty() {
        return;
    }
    let top: Vec<&Stmt> = ast.stmts.iter().collect();
    let Some(free) = unbound_sites(ast, &top, NAME) else {
        return;
    };
    let free: HashSet<ExprId> = free.into_iter().collect();
    for t in targets.into_iter().filter(|t| free.contains(t)) {
        let obj = ast.add_expr(Expr::Ident(GLOBAL.to_string()));
        ast.exprs[t.0 as usize] = Expr::Member {
            obj,
            name: NAME.to_string(),
        };
    }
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
        || !(read_as_value(ast) || written(ast))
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
        // a [[Set]] of the absent property creates it with the host's
        // attributes (writable, enumerable, configurable, unlike a
        // script binding), so the program may redefine or delete it;
        // it names no binding the program could shadow, such as `Object`
        format!("{GLOBAL}.{NAME} = {function};\n")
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

    /// The `fetch = …` targets that are global-object member writes
    /// after the injection, the injected install included.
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
            assert_eq!(member_writes(&ast), 2, "{src}");
        }
    }

    #[test]
    fn a_local_fetch_elsewhere_leaves_a_free_write_retargeted() {
        let src = "function g() { const fetch = 5; return fetch; }\nfetch = 1 as any;\nconst f: any = fetch;";
        let mut ast = parsed(src);
        inject(&mut ast);
        assert!(!toplevel_binds(&ast, "fetch"));
        assert_eq!(member_writes(&ast), 2);
    }

    #[test]
    fn a_define_property_on_the_global_object_is_a_write() {
        let src =
            "Object.defineProperty(globalThis, \"fetch\", { value: 1 });\nconst f: any = fetch;";
        let mut ast = parsed(src);
        assert!(super::written(&ast));
        inject(&mut ast);
        assert!(!toplevel_binds(&ast, "fetch"));
    }

    #[test]
    fn an_assign_or_define_properties_literal_is_a_write_with_no_read() {
        for src in [
            "Object.assign(globalThis, { tag: 1, fetch: 1 });\nfetch(\"u\");",
            "Object.assign(globalThis, {}, { fetch });\nfetch(\"u\");",
            "Object.defineProperties(globalThis, { fetch: { value: 1 } });\nfetch(\"u\");",
            "Object.assign(globalThis, { get fetch() { return 1; } });\nfetch(\"u\");",
        ] {
            let mut ast = parsed(src);
            assert!(super::written(&ast), "{src}");
            inject(&mut ast);
            assert!(!toplevel_binds(&ast, "fetch"), "{src}");
            assert_eq!(member_writes(&ast), 1, "{src}");
        }
    }

    #[test]
    fn an_assign_whose_keys_are_not_in_the_text_is_no_write() {
        for src in [
            "const k = \"fetch\";\nObject.assign(globalThis, { [k]: 1 });\nfetch(\"u\");",
            "const m: any = {};\nObject.assign(globalThis, m);\nfetch(\"u\");",
            "const m: any = {};\nObject.assign(globalThis, { ...m });\nfetch(\"u\");",
            "const o: any = {};\nObject.assign(o, { fetch: 1 });\nfetch(\"u\");",
        ] {
            assert!(!super::written(&parsed(src)), "{src}");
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
