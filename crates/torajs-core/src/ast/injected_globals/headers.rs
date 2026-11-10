//! The `Headers` interface (Fetch Standard §5.2) as a TypeScript class
//! ([`super::headers_src`] has the source) with the `none` guard, the
//! only one a program can make without a `Request` or a `Response`, so
//! no header name is forbidden.
//!
//! A `Headers` keeps its header list as two arrays, names lowercased
//! (every operation compares names without regard to ASCII case, and
//! the only names a program reads back are the sort-and-combine list's,
//! which are lowercased). The sort-and-combine list the iterators and
//! `forEach` read is computed once per change of the header list and
//! kept until the next one; each iterator step and each `forEach` call
//! reads it again, so a change made while iterating is seen by the
//! steps after it (WebIDL §3.7.9). The operations' `ByteString`
//! arguments stay `string`; a code unit above 0xFF in one is the
//! `TypeError` the conversion raises, checked with the name and value.
//!
//! The constructor's `init` is the one argument whose type the
//! interface does not tell (a union of a sequence of pairs and a
//! record, told apart by what the object has at run time), so it is
//! taken as `any` and converted by a helper; the class a program gets
//! takes an `init` only when some construction may hand it one (a
//! `new Headers(...)` with an argument, or a read of the class as a
//! value, which a subclass's heritage or a `Reflect.construct` is), so
//! `new Headers()` alone links no dynamic conversion.
//!
//! The class is injected for a program with a free read of `Headers`
//! (or of `globalThis.Headers`); a program that declares or binds the
//! name itself keeps its own, and one that never reads it pays nothing.

use crate::ast::{Ast, Expr, toplevel_binds};

use super::headers_src::{INIT_FN_SRC, class_src};

pub(super) const NAME: &str = "Headers";

/// Whether the class is injected: the program reads `Headers` free and
/// neither declares nor binds it.
pub(super) fn wanted(ast: &Ast) -> bool {
    let own = toplevel_binds(ast, NAME) || super::declares_class(ast, NAME);
    !own && super::read_free(ast, NAME)
}

/// Run only for a program that spells `Headers` (the entry scan of
/// `injected_globals`); `lean` for the class only a lean `Response`
/// makes ([`super::fetch_demand`]).
#[inline(never)]
pub(super) fn inject(ast: &mut Ast, lean: Option<&super::fetch_demand::Lean>) {
    if !wanted(ast) {
        return;
    }
    let init = takes_init(ast);
    let mut src = super::with_global_property(ast, &class_src(init, lean), NAME);
    if init {
        src.push_str(INIT_FN_SRC);
    }
    super::parse_in_front(ast, &src, NAME);
}

/// Some construction may hand the class an `init`: a `new Headers(...)`
/// with an argument, or a read of the class other than by `new`, bare
/// or through the global object.
fn takes_init(ast: &Ast) -> bool {
    super::reads_through_global_object(ast, NAME)
        || ast.exprs.iter().any(|e| match e {
            Expr::New {
                class_name, args, ..
            } => class_name == NAME && !args.is_empty(),
            Expr::Ident(n) => n == NAME,
            _ => false,
        })
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    /// (statements added, whether the class is bound by the injection,
    /// whether the init helper is)
    fn injected(src: &str) -> (usize, bool, bool) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let before = ast.stmts.len();
        let user = toplevel_binds(&ast, "Headers");
        inject(&mut ast, None);
        (
            ast.stmts.len() - before,
            toplevel_binds(&ast, "Headers") && !user,
            toplevel_binds(&ast, "__Headers_init"),
        )
    }

    #[test]
    fn a_free_read_injects_the_class() {
        let (added, class, init) = injected("console.log(new Headers().has(\"a\"));\n");
        assert!(added > 0 && class && !init);
        let (_, class, init) = injected("console.log(new Headers({ a: \"b\" }).get(\"a\"));\n");
        assert!(class && init);
        // a read as a value may construct it with an init
        let (_, class, init) = injected("console.log(typeof globalThis.Headers);\n");
        assert!(class && init);
        let (_, class, init) = injected("class H extends Headers {}\nconsole.log(new H());\n");
        assert!(class && init);
    }

    #[test]
    fn no_free_read_injects_nothing() {
        assert_eq!(injected("console.log(1);\n"), (0, false, false));
        let local = "function f(Headers: number) { return Headers; }\nf(1);\n";
        assert_eq!(injected(local), (0, false, false));
        let own = "class Headers {}\nconsole.log(new Headers());\n";
        assert_eq!(injected(own), (0, false, false));
        let nested = "function f() { class Headers {} return Headers; }\nconsole.log(f());\n";
        assert_eq!(injected(nested), (0, false, false));
        let member = "const o = { Headers: 1 };\nconsole.log(o.Headers);\n";
        assert_eq!(injected(member), (0, false, false));
    }
}
