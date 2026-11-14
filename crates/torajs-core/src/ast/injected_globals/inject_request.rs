//! The `Request` interface (Fetch Standard §5.4) as injected TypeScript
//! ([`super::request_src`]).
//!
//! Injected for a program with a free read of `Request` (or of
//! `globalThis.Request`); a program that declares or binds the name
//! keeps its own, and one that never reads it pays nothing. The class
//! reads `Headers`, which comes with it. Each class a body or a reader
//! needs is spliced in only for a program that has it: the `Blob`
//! branch and `blob()` for one that reads `Blob` or `File` or spells
//! `blob` (which then gets `Blob`), the `URLSearchParams` branch for one
//! that gets that class from the `url` injection, the `FormData` branch for one that got `FormData`.
//! A request's `signal` needs the `AbortSignal` class, which a program
//! that reads `Request` and spells `signal` gets ([`wants_signal`]); in
//! any other program the class has no `signal` attribute, and only
//! `undefined` or `null` converts as the `init`'s.

use super::super::{Ast, Expr, toplevel_binds};
use super::request_src::{Has, src};
use super::url::Plan;

pub(super) const NAME: &str = "Request";
/// The member a program reads a request's signal through.
const SIGNAL: &str = "signal";
/// The member a program reads a request's body as a Blob through.
const BLOB: &str = "blob";

/// The class is wanted and the program spells `signal`, so it needs the
/// abort classes before this injection runs.
pub(super) fn wants_signal(ast: &Ast) -> bool {
    spells(ast, SIGNAL) && wanted(ast)
}

fn wanted(ast: &Ast) -> bool {
    let own = toplevel_binds(ast, NAME) || super::declares_class(ast, NAME);
    !own && super::read_free(ast, NAME)
}

/// Some member read or string of the program is `name`.
fn spells(ast: &Ast, name: &str) -> bool {
    ast.exprs.iter().any(|e| match e {
        Expr::Member { name: n, .. } => n == name,
        Expr::String(s) => s == name,
        _ => false,
    })
}

/// Run only for a program that spells `Request` (the entry scan of
/// `injected_globals`); `signal` names the program's `AbortSignal`
/// class, `form` its `FormData` class; `urls` is what the `url`
/// injection will declare, the `URLSearchParams` class among it.
/// Answers the class's name when it was injected, and whether it reads
/// `Blob`.
#[inline(never)]
pub(super) fn inject(
    ast: &mut Ast,
    signal: Option<&str>,
    form: Option<&str>,
    urls: Option<&Plan>,
) -> Option<(&'static str, bool)> {
    if !wanted(ast) {
        return None;
    }
    let own = |n: &str| toplevel_binds(ast, n) || super::declares_class(ast, n);
    let read = |n: &str| !own(n) && super::read_free(ast, n);
    let blob = !own("Blob") && !own("File") && (read("Blob") || read("File") || spells(ast, BLOB));
    let has = Has {
        signal,
        blob,
        params: urls.and_then(Plan::params),
        form,
    };
    let src = super::with_global_property(ast, &src(&has), NAME);
    super::parse_in_front(ast, &src, NAME);
    Some((NAME, blob))
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> Option<(&'static str, bool)> {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let r = inject(&mut ast, None, None, None);
        assert_eq!(r.is_some(), toplevel_binds(&ast, "__Request_Init"), "{src}");
        r
    }

    #[test]
    fn a_free_read_injects_the_class() {
        let r = injected("console.log(new Request(\"http://a/\").url);\n");
        assert_eq!(r, Some(("Request", false)));
        assert!(injected("console.log(typeof globalThis.Request);\n").is_some());
        let blob = "new Request(\"http://a/\").blob();\n";
        assert_eq!(injected(blob), Some(("Request", true)));
    }

    #[test]
    fn its_own_declaration_keeps_it() {
        assert_eq!(injected("console.log(1);\n"), None);
        assert_eq!(injected("class Request {}\nnew Request();\n"), None);
        let local = "function f(Request: number) { return Request; }\nf(1);\n";
        assert_eq!(injected(local), None);
        let own_blob = "class Blob {}\nnew Request(\"http://a/\").blob();\n";
        assert_eq!(injected(own_blob), Some(("Request", false)));
    }
}
