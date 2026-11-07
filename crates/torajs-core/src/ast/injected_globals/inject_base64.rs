//! `atob(data)` and `btoa(data)` (HTML §8.3 "Base64 utility methods")
//! as TypeScript functions over the torajs-buffer kernels
//! (`ssa_lower_call_class_synth::base64`). The argument converts as a
//! WebIDL DOMString (ToString, so a Symbol is a TypeError); input the
//! algorithm rejects is an `InvalidCharacterError` DOMException.
//!
//! Each function is injected on its own, for a program with a free read
//! of its name (or of `globalThis.<name>`), so a program that calls only
//! `btoa` gets neither the decode kernels nor `atob`. A top-level
//! binding of the name is the program's own.

use super::super::{Ast, toplevel_binds};

pub(super) const ATOB: &str = "atob";
pub(super) const BTOA: &str = "btoa";

const ATOB_SRC: &str = r#"
function atob(data: any): string {
  const __s: string = `${data}`;
  if (!__torajs_atob_valid(__s)) {
    throw __DOMException_new("Invalid character", "InvalidCharacterError");
  }
  return __torajs_atob(__s);
}
"#;

const BTOA_SRC: &str = r#"
function btoa(data: any): string {
  const __s: string = `${data}`;
  if (!__torajs_btoa_valid(__s)) {
    throw __DOMException_new("Invalid character", "InvalidCharacterError");
  }
  return __torajs_btoa(__s);
}
"#;

/// Some read of `name` resolves past every scope of the program.
fn read_free(ast: &Ast, name: &str) -> bool {
    !toplevel_binds(ast, name)
        && (super::reads_through_global_object(ast, name)
            || (super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts).iter())
                .any(|n| n == name))
}

/// Run only for a program that spells `name`, one of [`ATOB`] /
/// [`BTOA`] (the entry scan of `injected_globals`); answers whether
/// the function was injected, which then needs the DOMException
/// factory.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast, name: &str) -> bool {
    if !read_free(ast, name) {
        return false;
    }
    let src = if name == ATOB { ATOB_SRC } else { BTOA_SRC };
    let src = super::with_global_property(ast, src, name);
    super::parse_in_front(ast, &src, name);
    true
}

#[cfg(test)]
mod tests {
    use super::{ATOB, BTOA, inject};
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    /// (whether `atob` was injected, whether `btoa` was)
    fn injected(src: &str) -> (bool, bool) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let a = inject(&mut ast, ATOB);
        let b = inject(&mut ast, BTOA);
        assert_eq!(a, a && toplevel_binds(&ast, ATOB));
        (a, b)
    }

    #[test]
    fn each_read_injects_its_own_function() {
        assert_eq!(injected("console.log(btoa(\"a\"));\n"), (false, true));
        assert_eq!(injected("console.log(atob(\"YQ==\"));\n"), (true, false));
        assert_eq!(
            injected("console.log(typeof globalThis.atob);\n"),
            (true, false)
        );
        assert_eq!(injected("console.log(atob(btoa(\"a\")));\n"), (true, true));
    }

    #[test]
    fn a_program_binding_of_the_name_wins() {
        assert_eq!(injected("console.log(1);\n"), (false, false));
        let own = "function atob(s: string) { return s; }\nconsole.log(atob(\"x\"));\n";
        assert_eq!(injected(own), (false, false));
        let local = "function f(btoa: number) { return btoa; }\nconsole.log(f(1));\n";
        assert_eq!(injected(local), (false, false));
    }
}
