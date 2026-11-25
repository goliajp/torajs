//! `fetch`: a function declaration ([`super::fetch_src`] has the
//! source) over the kernel that sends the request
//! (`ssa_lower_call_class_synth::fetch`), so a direct call and a call
//! through the value send through the same runtime entry, and a build
//! that leaves the network out replaces that entry for both. Its
//! responses are the injected `Response` class.
//!
//! A program that never reads `fetch` gets nothing, and so does one
//! that declares its own top-level `fetch` or targets a profile
//! without the host global.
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

use std::collections::HashSet;

use super::super::free_vars_write::unbound_sites;
use super::super::{Ast, Expr, ExprId, Stmt, toplevel_binds};
use super::fetch_src::Shape;
use crate::check_type_of_ident::host_names;

pub(super) const NAME: &str = "fetch";

const GLOBAL: &str = "globalThis";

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

/// [`super::fetch_src::src`] reading `Headers` by the name that class
/// is declared as.
fn fetch_source(
    ast: &Ast,
    lean: Option<&super::fetch_demand::Lean>,
    headers: bool,
    signal: Option<&str>,
    shape: Shape,
    install: impl FnOnce(&str) -> String,
) -> String {
    let src = super::fetch_src::src(lean.is_some(), headers, signal, shape, install);
    src.replace("$HDR", super::headers::class_name(ast))
}

/// Run only for a program that spells `fetch` (the entry scan of
/// `injected_globals`); true when the function was injected, the lean
/// one ([`super::fetch_demand`]) when `lean`, the typed one
/// ([`super::fetch_direct`]) when `direct` says so.
#[inline(never)]
pub(super) fn inject(
    ast: &mut Ast,
    lean: Option<&super::fetch_demand::Lean>,
    direct: Option<super::fetch_direct::Direct>,
    signal: Option<&'static str>,
) -> bool {
    if !host_names::available(NAME, host_names::profile(ast))
        || toplevel_binds(ast, NAME)
        || !(written(ast) || super::read_free(ast, NAME))
    {
        return false;
    }
    let headers = lean.is_none_or(|l| l.spells("headers"));
    if let Some(direct) = direct
        && super::fetch_direct::retarget(ast)
    {
        let asked = |r: &str| ast.recompile_requests.contains(r);
        let shape = Shape::Direct {
            any_input: asked(super::fetch_direct::ANY_INPUT_REQUEST),
            any: asked(super::fetch_direct::ANY_REQUEST),
            with_init: direct.with_init,
        };
        let src = fetch_source(ast, lean, headers, signal, shape, |f| format!("{f}\n"));
        super::splice_in_front(ast, &src);
        super::fetch_direct::unrecord(ast);
        return true;
    }
    retarget_bare_writes(ast);
    let src = if written(ast) {
        // a [[Set]] of the absent property creates it with the host's
        // attributes (writable, enumerable, configurable, unlike a
        // script binding), so the program may redefine or delete it;
        // it names no binding the program could shadow, such as `Object`
        fetch_source(ast, lean, headers, signal, Shape::Value, |f| {
            format!("{GLOBAL}.{NAME} = {f};\n")
        })
    } else if super::reads_through_global_object(ast, NAME) {
        // the injected declaration shadows the builtin in the G1
        // desugar, which then keeps `globalThis.fetch` a read of the
        // runtime object
        super::with_declared_property(
            &fetch_source(ast, lean, headers, signal, Shape::Value, |f| {
                format!("{f}\n")
            }),
            NAME,
        )
    } else {
        let src = fetch_source(ast, lean, headers, signal, Shape::Value, |f| {
            format!("{f}\n")
        });
        super::with_global_property(ast, &src, NAME)
    };
    super::splice_in_front(ast, &src);
    true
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
        inject(&mut ast, None, None, None);
        !before && toplevel_binds(&ast, "fetch")
    }

    #[test]
    fn a_value_read_gets_the_function() {
        assert!(injected("const f: any = fetch;"));
        assert!(injected("console.log(typeof fetch);"));
        assert!(injected("function g(h: any) {}\ng(fetch);"));
    }

    #[test]
    fn a_direct_call_gets_the_function_and_no_read_gets_nothing() {
        assert!(injected("fetch(\"http://127.0.0.1:1/\");"));
        assert!(!injected("console.log(\"x\");"));
        assert!(!injected("const o = { fetch: 1 };\nconsole.log(o.fetch);"));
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
            inject(&mut ast, None, None, None);
            assert!(!toplevel_binds(&ast, "fetch"), "{src}");
            assert!(super::written(&ast), "{src}");
            assert_eq!(member_writes(&ast), 2, "{src}");
        }
    }

    #[test]
    fn a_local_fetch_elsewhere_leaves_a_free_write_retargeted() {
        let src = "function g() { const fetch = 5; return fetch; }\nfetch = 1 as any;\nconst f: any = fetch;";
        let mut ast = parsed(src);
        inject(&mut ast, None, None, None);
        assert!(!toplevel_binds(&ast, "fetch"));
        assert_eq!(member_writes(&ast), 2);
    }

    #[test]
    fn a_define_property_on_the_global_object_is_a_write() {
        let src =
            "Object.defineProperty(globalThis, \"fetch\", { value: 1 });\nconst f: any = fetch;";
        let mut ast = parsed(src);
        assert!(super::written(&ast));
        inject(&mut ast, None, None, None);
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
            inject(&mut ast, None, None, None);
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
        inject(&mut ast, None, None, None);
        assert!(toplevel_binds(&ast, "fetch"));
        assert_eq!(member_writes(&ast), 0);
    }
}
