//! The `Request` interface (Fetch Standard §5.4) as injected TypeScript
//! ([`super::request_src`]).
//!
//! Injected for a program with a free read of `Request` (or of
//! `globalThis.Request`); a program that declares or binds the name
//! keeps its own, the injected class takes the hidden name
//! ([`super::hidden_names`]), and one that never reads it pays nothing.
//! The class reads `Headers` by the name it is declared as, and that
//! class comes with it. Each class a body or a reader needs is spliced
//! in only for a program that has it: the `Blob` branch and `blob()` for
//! one that reads `Blob` or `File` or spells `blob` (which then gets
//! `Blob`), the `URLSearchParams` branch for one that gets that class
//! from the `url` injection, the `FormData` branch for one that got
//! `FormData`. A request's `signal` needs the `AbortSignal` class, which
//! a program that reads `Request` and spells `signal` gets
//! ([`wants_signal`]); in any other program the class has no `signal`
//! attribute, and only `undefined` or `null` converts as the `init`'s.

use super::super::{Ast, toplevel_binds};
use super::hidden_names::Binding;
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
    super::spells_name(ast, SIGNAL) && Binding::read(ast, NAME).is_some()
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
    let b = Binding::read(ast, NAME)?;
    let own = |n: &str| toplevel_binds(ast, n) || super::declares_class(ast, n);
    let read = |n: &str| !own(n) && super::read_free(ast, n);
    let blob = !own("Blob")
        && !own("File")
        && (read("Blob") || read("File") || super::spells_name(ast, BLOB));
    let has = Has {
        signal,
        blob,
        params: urls.and_then(Plan::params),
        form,
    };
    let src = src(&has).replace("$REQ", b.class);
    let src = b.on_global(ast, &src.replace("$HDR", super::headers::class_name(ast)));
    super::parse_in_front(ast, &src, NAME);
    Some((b.class, blob))
}

#[cfg(test)]
mod tests {
    use super::{inject, wants_signal};
    use crate::ast::{Ast, Expr, Stmt, toplevel_binds};
    use crate::{lexer, parser};

    fn parsed(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        parser::parse(src, &tokens).expect("parses")
    }

    fn injected(src: &str) -> Option<(&'static str, bool)> {
        injected_into(src, false).0
    }

    /// What the injection answered, `script` for a script, and whether
    /// it defines a property on the global object.
    fn injected_into(src: &str, script: bool) -> (Option<(&'static str, bool)>, bool) {
        let mut ast = parsed(src);
        ast.sloppy_script_goal = script;
        let r = inject(&mut ast, None, None, None);
        assert_eq!(r.is_some(), toplevel_binds(&ast, "__Request_Init"), "{src}");
        let declare = |e: &Expr| matches!(e, Expr::Ident(n) if n == "__torajs_global_fn_declare");
        (r, ast.exprs.iter().any(declare))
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

    #[test]
    fn a_read_beside_the_programs_own_class_injects_the_hidden_one() {
        let own = "class Request { mine = 1; }\nconsole.log(new Request().mine);\n";
        let cast = format!("{own}const G: any = (globalThis as any).Request;\n");
        assert_eq!(
            injected_into(&cast, false),
            (Some(("__Request", false)), true)
        );
        let direct = format!("{own}const G: any = globalThis.Request;\n");
        assert_eq!(injected(&direct), Some(("__Request", false)));
        // a script's top-level function is the global object's property
        let script = "function Request() {}\nconsole.log((globalThis as any).Request);\n";
        assert_eq!(
            injected_into(script, true),
            (Some(("__Request", false)), false)
        );
    }

    #[test]
    fn a_read_beside_the_programs_own_class_wants_the_signal() {
        let src = "class Request {}\nconst G: any = (globalThis as any).Request;\nG.signal;\n";
        assert!(wants_signal(&parsed(src)));
        assert!(!wants_signal(&parsed(
            "class Request {}\nnew Request().signal;\n"
        )));
    }

    #[test]
    fn beside_the_programs_own_headers_class_it_reads_the_hidden_one() {
        let mut ast = parsed("class Headers { mine = 1; }\nnew Request(\"http://a/\");\n");
        assert!(inject(&mut ast, None, None, None).is_some());
        super::super::headers::inject(&mut ast, None);
        assert!(toplevel_binds(&ast, "__Headers"));
        let named = |s: &Stmt| matches!(s, Stmt::ClassDecl { name, .. } if name == "Headers");
        assert_eq!(ast.stmts.iter().filter(|s| named(s)).count(), 1);
    }
}
