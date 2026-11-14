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
//! keeps its own, and one that never reads it pays nothing.

use super::super::{Ast, toplevel_binds};
use super::{url_pattern_canon_src, url_pattern_class_src, url_pattern_ctor_src};
use super::{url_pattern_parse_src, url_pattern_tokens_src};

pub(super) const NAME: &str = "URLPattern";

/// Run only for a program that spells `URLPattern` (the entry scan of
/// `injected_globals`). Answers the class's name when it was injected.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) -> Option<&'static str> {
    let own = toplevel_binds(ast, NAME) || super::declares_class(ast, NAME);
    if own || !super::read_free(ast, NAME) {
        return None;
    }
    let src = [
        url_pattern_tokens_src::TOKENS,
        url_pattern_parse_src::PARSE,
        url_pattern_canon_src::CANON,
        url_pattern_ctor_src::CTOR,
        url_pattern_class_src::CLASS,
    ]
    .concat();
    let src = super::with_global_property(ast, &src, NAME);
    super::parse_in_front(ast, &src, NAME);
    Some(NAME)
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> Option<&'static str> {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let r = inject(&mut ast);
        assert_eq!(
            r.is_some(),
            toplevel_binds(&ast, "__URLPattern_parseCtor"),
            "{src}"
        );
        r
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
}
