//! The `DOMException` interface (WebIDL §2.8.1) as a TypeScript class
//! over `Error`: `new DOMException(message?, name?)`, `name`,
//! `message`, the legacy `code` of the name, `[object DOMException]`.
//! WebIDL makes `name` an accessor on the prototype; here it is the
//! instance's own `name` of the Error family, kept non-enumerable, so
//! the instance enumerates no property of its own. The 25 legacy code
//! constants are read-only enumerable data properties of the class
//! and of its prototype.
//!
//! Injected for a program with a free read of `DOMException` (or a
//! read of `globalThis.DOMException`), and for the injected `crypto`
//! object, whose `getRandomValues` throws one through the factory
//! [`FACTORY`]. A program that declares a `DOMException` of its own
//! keeps it; the injected class then takes the hidden name, and the
//! global object still holds it under `DOMException`.

use super::super::{Ast, Expr};
use super::hidden_names::Binding;

pub(super) const NAME: &str = "DOMException";
/// What the injected `crypto` object calls to build its exceptions.
pub(super) const FACTORY: &str = "__DOMException_new";
/// What the injected `structuredClone` calls to tell a DOMException
/// from the rest of the Error family, whichever name the class took.
const BRAND: &str = "__DOMException_is";

/// The legacy code constants, in the order of their values 1..=25.
const CODES: [&str; 25] = [
    "INDEX_SIZE_ERR",
    "DOMSTRING_SIZE_ERR",
    "HIERARCHY_REQUEST_ERR",
    "WRONG_DOCUMENT_ERR",
    "INVALID_CHARACTER_ERR",
    "NO_DATA_ALLOWED_ERR",
    "NO_MODIFICATION_ALLOWED_ERR",
    "NOT_FOUND_ERR",
    "NOT_SUPPORTED_ERR",
    "INUSE_ATTRIBUTE_ERR",
    "INVALID_STATE_ERR",
    "SYNTAX_ERR",
    "INVALID_MODIFICATION_ERR",
    "NAMESPACE_ERR",
    "INVALID_ACCESS_ERR",
    "VALIDATION_ERR",
    "TYPE_MISMATCH_ERR",
    "SECURITY_ERR",
    "NETWORK_ERR",
    "ABORT_ERR",
    "URL_MISMATCH_ERR",
    "QUOTA_EXCEEDED_ERR",
    "TIMEOUT_ERR",
    "INVALID_NODE_TYPE_ERR",
    "DATA_CLONE_ERR",
];

/// `$C` is the class binding, `$STATICS` / `$GETTERS` the constants'
/// declarations on the class and on its instances, `$NAMES` their names
/// as an array literal. The declarations give the constants their
/// types; the static block makes each one the data property WebIDL
/// §3.7.3 defines, on the class and on its prototype, and `code` an
/// enumerable attribute (§3.7.6).
const CLASS_SRC: &str = r#"
class $C extends Error {
$STATICS  constructor(message: string = "", name: string = "Error") {
    super(message);
    Object.defineProperty(this, "name", {
      value: name,
      writable: true,
      enumerable: false,
      configurable: true,
    });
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
$GETTERS  get [Symbol.toStringTag](): string {
    return "DOMException";
  }
  static {
    const names: string[] = $NAMES;
    for (let i = 0; i < names.length; i++) {
      const d = { value: i + 1, writable: false, enumerable: true, configurable: false };
      Object.defineProperty($C, names[i], d);
      Object.defineProperty($C.prototype, names[i], d);
    }
    Object.defineProperty($C.prototype, "code", { enumerable: true });
  }
}
"#;

const FACTORY_SRC: &str = r#"
function __DOMException_new(message: string, name: string): $C {
  return new $C(message, name);
}
"#;

const BRAND_SRC: &str = r#"
function __DOMException_is(v: any): boolean {
  return v instanceof $C;
}
"#;

/// Run only for a program that spells `DOMException` or the factory, or
/// that got the injected `crypto` object (the entry scan of
/// `injected_globals`).
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) {
    let factory = (ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == FACTORY));
    let brand = (ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == BRAND));
    let Some(b) = Binding::read(ast, NAME).or_else(|| factory.then(|| Binding::of(ast, NAME)))
    else {
        return;
    };
    let mut src = class_src().replace("$C", b.class);
    if factory {
        src.push_str(&FACTORY_SRC.replace("$C", b.class));
    }
    if brand {
        src.push_str(&BRAND_SRC.replace("$C", b.class));
    }
    let src = b.on_global(ast, &src);
    super::parse_in_front(ast, &src, NAME);
}

/// [`CLASS_SRC`] with the constants written out.
fn class_src() -> String {
    let (mut statics, mut getters) = (String::new(), String::new());
    for (i, name) in CODES.iter().enumerate() {
        let v = i + 1;
        statics.push_str(&format!("  static readonly {name}: number = {v};\n"));
        getters.push_str(&format!("  get {name}(): number {{ return {v}; }}\n"));
    }
    let names: Vec<String> = CODES.iter().map(|n| format!("\"{n}\"")).collect();
    (CLASS_SRC.replace("$STATICS", &statics))
        .replace("$GETTERS", &getters)
        .replace("$NAMES", &format!("[{}]", names.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, Expr, Stmt, toplevel_binds};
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

    /// The program after the injection, `script` for a script, and
    /// whether the injection defines a property on the global object.
    fn program(src: &str, script: bool) -> (Ast, bool) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        ast.sloppy_script_goal = script;
        inject(&mut ast);
        let declare = |e: &Expr| matches!(e, Expr::Ident(n) if n == "__torajs_global_fn_declare");
        let defines = ast.exprs.iter().any(declare);
        (ast, defines)
    }

    #[test]
    fn a_read_through_the_global_object_beside_a_declaration_gets_the_hidden_class() {
        for read in [
            "(globalThis as any).DOMException",
            "globalThis.DOMException",
        ] {
            let src = format!("class DOMException {{ mine = 1 }}\nconsole.log({read});\n");
            let (ast, defines) = program(&src, false);
            assert!(defines && toplevel_binds(&ast, "__DOMException"), "{read}");
            let own =
                |s: &Stmt| matches!(s, Stmt::ClassDecl { name, .. } if name == "DOMException");
            assert_eq!(ast.stmts.iter().filter(|s| own(s)).count(), 1, "{read}");
            let key = |e: &Expr| matches!(e, Expr::String(s) if s == "DOMException");
            assert!(ast.exprs.iter().any(key), "{read}");
            assert!(
                ast.injected_source_classes.contains("__DOMException"),
                "{read}"
            );
        }
    }

    #[test]
    fn no_global_property_without_a_global_value_use_or_under_a_script_binding() {
        let factory = "class DOMException {}\nthrow __DOMException_new(\"m\", \"AbortError\");\n";
        let (ast, defines) = program(factory, false);
        assert!(!defines && toplevel_binds(&ast, "__DOMException"));
        let script = "function DOMException() {}\nconsole.log((globalThis as any).DOMException);\n";
        let (ast, defines) = program(script, true);
        assert!(!defines && toplevel_binds(&ast, "__DOMException"));
    }
}
