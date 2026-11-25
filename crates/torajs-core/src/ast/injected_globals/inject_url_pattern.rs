//! The `URLPattern` interface (URL Pattern Standard) as injected
//! TypeScript: the tokenizer ([`super::url_pattern_tokens_src`]), the
//! pattern parser with the regular expression and pattern string it
//! generates ([`super::url_pattern_parse_src`]), the canonicalizations
//! and `URLPatternInit` processing ([`super::url_pattern_canon_src`]),
//! the constructor string parser ([`super::url_pattern_ctor_src`]) and
//! the class ([`super::url_pattern_class_src`]).
//!
//! A component compiles to a `RegExp` with the `v` flag (`vi` with
//! `ignoreCase`, which the pathname, search and hash take), and a
//! canonicalization runs the URL parser through the `URL` class's
//! kernels, so a program gets neither `URL` nor `URLSearchParams` with
//! it. A result's groups are those of the component's group name list,
//! so a named group inside a regexp group is not one. A hostname that
//! needs UTS #46 processing throws the `TypeError` the `URL` kernels
//! throw for it.
//!
//! Injected for a program with a free read of `URLPattern` (or of
//! `globalThis.URLPattern`); a program that declares or binds the name
//! keeps its own, the injected class takes the hidden name
//! ([`super::hidden_names`]), and one that never reads it pays nothing.

use super::super::Ast;
use super::hidden_names::Binding;
use super::{url_pattern_canon_src, url_pattern_class_src, url_pattern_ctor_src};
use super::{url_pattern_parse_src, url_pattern_tokens_src};

pub(super) const NAME: &str = "URLPattern";

/// Run only for a program that spells `URLPattern` (the entry scan of
/// `injected_globals`). Answers the class's name when it was injected.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) -> Option<&'static str> {
    let b = Binding::read(ast, NAME)?;
    let src = [
        url_pattern_tokens_src::TOKENS,
        url_pattern_parse_src::PARSE,
        url_pattern_canon_src::CANON,
        url_pattern_ctor_src::CTOR,
        url_pattern_class_src::CLASS,
    ]
    .concat();
    let src = b.on_global(ast, &src.replace("$UPAT", b.class));
    super::parse_in_front(ast, &src, NAME);
    Some(b.class)
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, Expr, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> Option<&'static str> {
        injected_into(src, false).0
    }

    /// What the injection answered, `script` for a script, and whether
    /// it defines a property on the global object.
    fn injected_into(src: &str, script: bool) -> (Option<&'static str>, bool) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        ast.sloppy_script_goal = script;
        let r = inject(&mut ast);
        assert_eq!(
            r.is_some(),
            toplevel_binds(&ast, "__URLPattern_parseCtor"),
            "{src}"
        );
        let declare = |e: &Expr| matches!(e, Expr::Ident(n) if n == "__torajs_global_fn_declare");
        (r, ast.exprs.iter().any(declare))
    }

    #[test]
    fn a_free_read_injects_the_class() {
        let src = "console.log(new URLPattern({ pathname: \"/:id\" }).pathname);\n";
        assert_eq!(injected(src), Some("URLPattern"));
        assert!(injected("console.log(typeof globalThis.URLPattern);\n").is_some());
    }

    #[test]
    fn its_own_declaration_keeps_it() {
        assert_eq!(injected("console.log(1);\n"), None);
        assert_eq!(injected("class URLPattern {}\nnew URLPattern();\n"), None);
        let local = "function f(URLPattern: number) { return URLPattern; }\nf(1);\n";
        assert_eq!(injected(local), None);
    }

    #[test]
    fn a_read_beside_the_programs_own_class_injects_the_hidden_one() {
        let own = "class URLPattern { mine = 1; }\nconsole.log(new URLPattern().mine);\n";
        let cast = format!("{own}const G: any = (globalThis as any).URLPattern;\n");
        assert_eq!(injected_into(&cast, false), (Some("__URLPattern"), true));
        let direct = format!("{own}const G: any = globalThis.URLPattern;\n");
        assert_eq!(injected(&direct), Some("__URLPattern"));
        // a script's top-level function is the global object's property
        let script = "function URLPattern() {}\nconsole.log((globalThis as any).URLPattern);\n";
        assert_eq!(injected_into(script, true), (Some("__URLPattern"), false));
    }
}
