//! The `Response` interface (Fetch Standard §6.5) as a TypeScript class
//! ([`super::response_src`] has the source), for the response a `fetch`
//! answers and for one the program constructs.
//!
//! The class is injected for a program with a free read of `Response`
//! (or of `globalThis.Response`), and for one that gets the injected
//! `fetch`, which builds its responses with it; it reads `Headers` by
//! the name that class is declared as, and the class comes with it. A
//! program that declares or binds the name itself keeps its own, and
//! one that reads neither name pays nothing.

use crate::ast::{Ast, toplevel_binds};

pub(super) const NAME: &str = "Response";

/// Run only for a program that spells `Response` or gets `fetch` (the
/// entry scan of `injected_globals`); true when the class was injected,
/// the lean one ([`super::fetch_demand`]) when `lean`. `for_fetch` when
/// the injected `fetch` builds its responses through it; `signal` names
/// the program's `AbortSignal` class, with which that `fetch` is
/// abortable and a response's body may still be arriving
/// ([`super::response_src::src`]).
#[inline(never)]
pub(super) fn inject(
    ast: &mut Ast,
    lean: Option<&super::fetch_demand::Lean>,
    for_fetch: bool,
    signal: Option<&str>,
) -> bool {
    let own = toplevel_binds(ast, NAME) || super::declares_class(ast, NAME);
    if own || !(for_fetch || super::read_free(ast, NAME)) {
        return false;
    }
    // the lean fetch has no abortable path, so its Response has no body
    // still arriving even when the program has an AbortSignal
    let pends = for_fetch && signal.is_some() && lean.is_none();
    let src =
        super::response_src::src(lean, pends).replace("$HDR", super::headers::class_name(ast));
    let src = super::with_global_property(ast, &src, NAME);
    super::parse_in_front(ast, &src, NAME);
    true
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let user = toplevel_binds(&ast, "Response");
        let done = inject(&mut ast, None, false, None);
        assert_eq!(done, !user && toplevel_binds(&ast, "Response"), "{src}");
        done
    }

    #[test]
    fn a_free_read_injects_the_class() {
        assert!(injected("console.log(new Response(\"a\").status);\n"));
        assert!(injected("console.log(typeof globalThis.Response);\n"));
    }

    #[test]
    fn no_free_read_injects_nothing() {
        assert!(!injected("console.log(1);\n"));
        assert!(!injected(
            "class Response {}\nconsole.log(new Response());\n"
        ));
        assert!(!injected(
            "function f(Response: number) { return Response; }\nf(1);\n"
        ));
    }
}
