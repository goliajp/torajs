//! The `DOMException` interface (WebIDL §2.8.1) as a TypeScript class
//! over `Error`: `new DOMException(message?, name?)`, `name`,
//! `message`, the legacy `code` of the name, `[object DOMException]`.
//!
//! Injected for a program with a free read of `DOMException` (or a
//! read of `globalThis.DOMException`), and for the injected `crypto`
//! object, whose `getRandomValues` throws one through the factory
//! [`FACTORY`]. A program that declares a `DOMException` of its own
//! keeps it; the class the factory builds then takes a hidden binding
//! name.

use super::{Ast, Expr, Stmt, toplevel_binds};

pub(super) const NAME: &str = "DOMException";
/// The binding the class takes when the program declares the name.
const HIDDEN: &str = "__DOMException";
/// What the injected `crypto` object calls to build its exceptions.
pub(super) const FACTORY: &str = "__DOMException_new";

/// `$C` is the class binding.
const CLASS_SRC: &str = r#"
class $C extends Error {
  constructor(message: string = "", name: string = "Error") {
    super(message);
    this.name = name;
  }
  get code(): number {
    switch (this.name) {
      case "IndexSizeError": return 1;
      case "HierarchyRequestError": return 3;
      case "WrongDocumentError": return 4;
      case "InvalidCharacterError": return 5;
      case "NoModificationAllowedError": return 7;
      case "NotFoundError": return 8;
      case "NotSupportedError": return 9;
      case "InUseAttributeError": return 10;
      case "InvalidStateError": return 11;
      case "SyntaxError": return 12;
      case "InvalidModificationError": return 13;
      case "NamespaceError": return 14;
      case "InvalidAccessError": return 15;
      case "TypeMismatchError": return 17;
      case "SecurityError": return 18;
      case "NetworkError": return 19;
      case "AbortError": return 20;
      case "URLMismatchError": return 21;
      case "QuotaExceededError": return 22;
      case "TimeoutError": return 23;
      case "InvalidNodeTypeError": return 24;
      case "DataCloneError": return 25;
    }
    return 0;
  }
  get [Symbol.toStringTag](): string {
    return "DOMException";
  }
}
"#;

const FACTORY_SRC: &str = r#"
function __DOMException_new(message: string, name: string): $C {
  return new $C(message, name);
}
"#;

/// Run only for a program that spells `DOMException` or the factory, or
/// that got the injected `crypto` object (the entry scan of
/// `injected_globals`).
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) {
    let factory = (ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == FACTORY));
    let own = toplevel_binds(ast, NAME) || declares_class(ast);
    if !factory && (own || !read_free(ast)) {
        return;
    }
    let class = if own { HIDDEN } else { NAME };
    let mut src = CLASS_SRC.replace("$C", class);
    if factory {
        src.push_str(&FACTORY_SRC.replace("$C", class));
    }
    if !own {
        src = super::injected_globals::with_global_property(ast, &src, NAME);
    }
    let tokens = crate::lexer::tokenize(&src).expect("DOMException lex");
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let spelled = super::injected_globals::program_spells_declare(ast);
    let offset = crate::parser::parse_into(&src, &tokens, ast).expect("DOMException parse");
    super::injected_globals::unrecord_declare(ast, spelled);
    // the parsed spans index this source, not the program's: they take
    // the (0,0) "no user source" sentinel
    let sentinel = crate::lexer::Span { start: 0, end: 0 };
    for sp in ast.type_ann_spans.iter_mut().skip(type_ann_base) {
        *sp = sentinel;
    }
    for sp in ast.expr_spans.iter_mut().skip(expr_base) {
        *sp = sentinel;
    }
    for s in &mut ast.stmts[offset..] {
        crate::modules::splice::clear_injected_spans(s);
    }
    let injected: Vec<Stmt> = ast.stmts.split_off(offset);
    ast.stmts.splice(0..0, injected);
}

/// Some read of `DOMException` resolves past every scope of the program.
fn read_free(ast: &Ast) -> bool {
    super::injected_globals::reads_through_global_object(ast, NAME)
        || (super::free_vars::free_vars_of_body(ast, &[], &ast.stmts).iter()).any(|n| n == NAME)
}

/// Some class declaration anywhere in the program is named
/// `DOMException`: a nested one is hoisted to the top level later,
/// where it would collide with the injected class.
fn declares_class(ast: &Ast) -> bool {
    let mut counts = std::collections::HashMap::new();
    let arrow_bodies = ast.exprs.iter().filter_map(|e| match e {
        Expr::ArrowFn { body, .. } => Some(body),
        _ => None,
    });
    for s in ast.stmts.iter().chain(arrow_bodies.flatten()) {
        super::hoist_nested_classes_census::count_class_decl_names(s, &mut counts);
    }
    counts.contains_key(NAME)
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    /// (statements added, whether `DOMException` / the hidden name /
    /// the factory is bound at the top level)
    fn injected(src: &str) -> (usize, bool, bool, bool) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let before = ast.stmts.len();
        let user_class = toplevel_binds(&ast, "DOMException");
        inject(&mut ast);
        (
            ast.stmts.len() - before,
            toplevel_binds(&ast, "DOMException") && !user_class,
            toplevel_binds(&ast, "__DOMException"),
            toplevel_binds(&ast, "__DOMException_new"),
        )
    }

    #[test]
    fn a_free_read_injects_the_class() {
        let r = injected("console.log(new DOMException(\"m\", \"AbortError\").code);\n");
        assert_eq!(r, (1, true, false, false));
        // the read through the global object also defines the class on it
        let r = injected("console.log(typeof globalThis.DOMException);\n");
        assert_eq!(r, (2, true, false, false));
    }

    #[test]
    fn no_read_injects_nothing() {
        assert_eq!(injected("console.log(1);\n"), (0, false, false, false));
        let local = "function f(DOMException: number) { return DOMException; }\nf(1);\n";
        assert_eq!(injected(local), (0, false, false, false));
    }

    #[test]
    fn the_factory_brings_the_class() {
        let r = injected("throw __DOMException_new(\"m\", \"AbortError\");\n");
        assert_eq!(r, (2, true, false, true));
    }

    #[test]
    fn a_declaration_of_the_name_wins() {
        let own = "class DOMException {}\nconsole.log(DOMException);\n";
        assert_eq!(injected(own), (0, false, false, false));
        let nested = "function f() { class DOMException {} return DOMException; }\n\
                      console.log(f(), __DOMException_new(\"m\", \"n\"));\n";
        assert_eq!(injected(nested), (2, false, true, true));
    }
}
