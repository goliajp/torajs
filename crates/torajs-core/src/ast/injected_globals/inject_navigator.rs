//! The `navigator` object WinterTC requires (HTML §8.9.1.1, the
//! `NavigatorID` mixin's `userAgent`): a read-only getter on the
//! prototype answering `torajs/<version>`, the same
//! `<runtime>/<version>` shape Node (`Node.js/<major>`) and bun
//! (`Bun/<version>`) answer, and `[object Navigator]` as its tag.
//!
//! WebIDL makes the attribute enumerable and the tag a data property;
//! here both are class getters, so neither is enumerable and the tag is
//! an accessor. Making them WebIDL's shape takes `Object.defineProperty`,
//! which links the dynamic object runtime into every program that reads
//! `navigator` (a program printing `navigator.userAgent` went from
//! 116 KB to 545 KB).
//!
//! Injected for a program with a free read of `navigator` (or of
//! `globalThis.navigator`); a top-level binding of the name is the
//! program's own.

use super::super::{Ast, toplevel_binds};

pub(super) const NAME: &str = "navigator";

const SRC: &str = concat!(
    r#"
class __Navigator {
  get userAgent(): string {
    return "torajs/"#,
    env!("CARGO_PKG_VERSION"),
    r#"";
  }
  get [Symbol.toStringTag](): string {
    return "Navigator";
  }
}
const navigator: __Navigator = new __Navigator();
"#
);

/// Some read of `navigator` resolves past every scope of the program.
fn read_free(ast: &Ast) -> bool {
    !toplevel_binds(ast, NAME)
        && (super::reads_through_global_object(ast, NAME)
            || (super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts).iter())
                .any(|n| n == NAME))
}

/// Run only for a program that spells `navigator` (the entry scan of
/// `injected_globals`).
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) {
    if !read_free(ast) {
        return;
    }
    let src = super::with_global_property(ast, SRC, NAME);
    super::parse_in_front(ast, &src, NAME);
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    /// (statements added, whether the object's class is bound)
    fn injected(src: &str) -> (usize, bool) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let before = ast.stmts.len();
        inject(&mut ast);
        (
            ast.stmts.len() - before,
            toplevel_binds(&ast, "__Navigator"),
        )
    }

    #[test]
    fn a_free_read_injects_the_object() {
        assert_eq!(injected("console.log(navigator.userAgent);\n"), (2, true));
        assert!(injected("console.log(typeof globalThis.navigator);\n").1);
    }

    #[test]
    fn no_free_read_injects_nothing() {
        assert_eq!(injected("console.log(1);\n"), (0, false));
        let own = "const navigator = { userAgent: \"x\" };\nconsole.log(navigator);\n";
        assert_eq!(injected(own), (0, false));
        let local = "function f(navigator: number) { return navigator; }\nf(1);\n";
        assert_eq!(injected(local), (0, false));
    }
}
