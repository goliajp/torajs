//! The `URL` interface (URL Standard §6.1) as a TypeScript class over
//! the kernels of `ssa_lower_call_class_synth::url`: an instance holds
//! its href and nothing else, and every other attribute is read out of
//! it.
//!
//! Where the class alone does not answer as the interface does, the
//! checker records the argument and the hand-over to the lowerer
//! rewrites it ([`rewrite_args`]):
//!
//! - a `URL` object as the input or base of the constructor,
//!   `canParse` or `parse` reads as its `href`, which is what WebIDL's
//!   `USVString` conversion answers for it (its stringifier). The
//!   parameters stay `string`: a `string | URL` parameter would be
//!   lowered through the dynamic `any` lane and link the dynamic
//!   runtime into every program that uses `URL`;
//! - a `URL` handed to a console method prints as the inspect kernel
//!   lays it out, the way bun prints a `URL`.
//!
//! What is not written yet is refused by the checker as not yet
//! supported, never run with a different meaning: the attribute
//! setters (§6.1's "basic URL parser with a state override",
//! [`unsupported_write`]), `searchParams` ([`unsupported_read`]), and a
//! console argument whose type holds a `URL` below its top
//! ([`unsupported_print`]).
//!
//! The kernels raise the `TypeError`s (`flags` 2 asks the parse kernel
//! to raise for an input that is not a URL, `flags` 1 says a base is
//! given), so the class constructs no error object of its own and a
//! program that never throws one does not link the error machinery.
//! The parser does not do UTS #46 processing, so for an input whose
//! domain needs it the result is undecided. That is never answered as
//! a success or a failure: the constructor, `canParse` and `parse`
//! throw a `TypeError` saying international domain names are not
//! supported yet, and so does `origin` for a `blob` URL whose inner
//! URL's domain needs it.
//!
//! Injected for a program with a free read of `URL` (or a read of
//! `globalThis.URL`). A program that declares a `URL` of its own keeps
//! it and gets nothing.

use std::collections::{HashMap, HashSet};

use super::super::{Ast, Expr, ExprId, toplevel_binds};
use crate::check::Type;

pub(super) const NAME: &str = "URL";
/// The helper the injected source declares beside the class; that the
/// program has it without having spelled it is what tells the injected
/// class from a program's own `URL`.
const HREF_FN: &str = "__URL_href";
/// The attributes the interface defines a setter for.
const SETTABLE: [&str; 10] = [
    "href", "protocol", "username", "password", "host", "hostname", "port", "pathname", "search",
    "hash",
];

/// `$PARTS` is the getters of the components the part kernel reads.
const CLASS_SRC: &str = r#"
function __URL_href(url: string, base: string | undefined, flags: number): string {
  return base === undefined
    ? __torajs_url_parse(url, "", flags)
    : __torajs_url_parse(url, base, flags + 1);
}
class URL {
  #href: string;
  constructor(url: string, base?: string) {
    this.#href = __URL_href(url, base, 2);
  }
  get href(): string {
    return this.#href;
  }
  get origin(): string {
    return __torajs_url_part(this.#href, 9);
  }
$PARTS  toString(): string {
    return this.#href;
  }
  toJSON(): string {
    return this.#href;
  }
  static canParse(url: string, base?: string): boolean {
    return __URL_href(url, base, 0) !== "";
  }
  static parse(url: string, base?: string): URL | null {
    if (__URL_href(url, base, 0) === "") {
      return null;
    }
    return new URL(url, base);
  }
}
"#;

/// The getters the part kernel answers, by its index of each.
const PARTS: [&str; 9] = [
    "protocol", "username", "password", "host", "hostname", "port", "pathname", "search", "hash",
];

/// Run only for a program that spells `URL` (the entry scan of
/// `injected_globals`).
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) {
    if toplevel_binds(ast, NAME) || declares_class(ast) || !read_free(ast) {
        return;
    }
    let mut parts = String::new();
    for (i, name) in PARTS.iter().enumerate() {
        parts.push_str(&format!(
            "  get {name}(): string {{\n    return __torajs_url_part(this.#href, {i});\n  }}\n"
        ));
    }
    let src = CLASS_SRC.replace("$PARTS", &parts);
    let src = super::with_global_property(ast, &src, NAME);
    let spelled = ast.source_dunder_idents.contains(HREF_FN);
    super::splice_in_front(ast, &src);
    if !spelled {
        ast.source_dunder_idents.remove(HREF_FN);
    }
}

/// Whether the class `class` is the injected `URL`: the program has
/// its helper without having spelled it.
fn is_injected(ast: &Ast, class: &str) -> bool {
    class == NAME && !ast.source_dunder_idents.contains(HREF_FN) && toplevel_binds(ast, HREF_FN)
}

/// The checker's error for a write of `field` on an instance of the
/// class `class`, when that is the injected `URL` and the field one
/// of its attributes with a setter, which this class does not have yet.
pub(crate) fn unsupported_write(ast: &Ast, class: &str, field: &str) -> Option<String> {
    (SETTABLE.contains(&field) && is_injected(ast, class)).then(|| {
        format!(
            "not yet supported: setting `URL.{field}`; the URL attribute setters are not \
             implemented yet"
        )
    })
}

/// The checker's error for a read of `field` on an instance of the
/// class `class`, when that is the injected `URL` and the field its
/// `searchParams`, which this class does not have yet.
pub(crate) fn unsupported_read(ast: &Ast, class: &str, field: &str) -> Option<String> {
    (field == "searchParams" && is_injected(ast, class)).then(|| {
        "not yet supported: `URL.searchParams`; `URLSearchParams` is not implemented yet"
            .to_string()
    })
}

/// An instance of the class `class` passed to the function `callee`
/// reads as its `href`: the class is the injected `URL` and the callee
/// its constructor, `canParse` or `parse`.
pub(crate) fn href_arg(ast: &Ast, callee: &str, class: &str) -> bool {
    let entry = matches!(
        callee,
        "__new_URL" | "__sm_URL__canParse" | "__sm_URL__parse"
    );
    entry && is_injected(ast, class)
}

/// Whether a console argument of type `ty` is an instance of the
/// injected `URL`, which prints through the inspect kernel.
pub(crate) fn printed(ast: &Ast, ty: &Type) -> bool {
    matches!(ty, Type::ClassRef(c) if is_injected(ast, c))
}

/// The checker's error for a console argument of type `ty` that holds
/// an instance of the injected `URL` below its top (a field, an
/// element, a union member), which the value printer would not lay out
/// the way bun does.
pub(crate) fn unsupported_print(ast: &Ast, ty: &Type) -> Option<String> {
    (!printed(ast, ty) && holds(ast, ty)).then(|| {
        "not yet supported: printing a `URL` inside another value; print the `URL` itself"
            .to_string()
    })
}

fn holds(ast: &Ast, ty: &Type) -> bool {
    match ty {
        Type::ClassRef(c) => is_injected(ast, c),
        Type::Array(t) | Type::Nullable(t) | Type::Promise(t) | Type::MapIter(t) => holds(ast, t),
        Type::Map(k, v) | Type::Dict(k, v) => holds(ast, k) || holds(ast, v),
        Type::Union(ts) => ts.iter().any(|t| holds(ast, t)),
        Type::Struct(fields) => fields.iter().any(|(_, t)| holds(ast, t)),
        _ => false,
    }
}

/// How the hand-over rewrites an argument the checker recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ArgRead {
    /// `u` becomes `u.href`.
    Href,
    /// `u` becomes `__torajs_url_inspect(u.href)`.
    Printed,
}

/// Rewrites each recorded `(call, argument index, read)` in `ast`,
/// typing the expressions it makes in `types`.
pub(crate) fn rewrite_args(
    ast: &mut Ast,
    reads: HashSet<(ExprId, usize, ArgRead)>,
    types: &mut HashMap<ExprId, Type>,
) {
    let mut reads: Vec<_> = reads.into_iter().collect();
    reads.sort();
    for (call, i, read) in reads {
        let Expr::Call { args, .. } = ast.get_expr(call) else {
            continue;
        };
        let obj = args[i];
        let name = "href".to_string();
        let mut arg = ast.add_expr(Expr::Member { obj, name });
        types.insert(arg, Type::String);
        if read == ArgRead::Printed {
            let kernel = crate::ssa_lower_call_class_synth::url::INSPECT;
            let callee = ast.add_expr(Expr::Ident(kernel.to_string()));
            let kernel_ty = crate::ssa_lower_call_class_synth::url::kernel_ty(kernel);
            types.insert(callee, kernel_ty.expect("the inspect kernel is typed"));
            let args = vec![arg];
            arg = ast.add_expr(Expr::Call { callee, args });
            types.insert(arg, Type::String);
        }
        if let Expr::Call { args, .. } = &mut ast.exprs[call.0 as usize] {
            args[i] = arg;
        }
    }
}

/// Some read of `URL` resolves past every scope of the program.
fn read_free(ast: &Ast) -> bool {
    super::reads_through_global_object(ast, NAME)
        || (super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts).iter())
            .any(|n| n == NAME)
}

/// Some class declaration anywhere in the program is named `URL`: a
/// nested one is hoisted to the top level later, where it would
/// collide with the injected class.
fn declares_class(ast: &Ast) -> bool {
    let mut counts = std::collections::HashMap::new();
    let arrow_bodies = ast.exprs.iter().filter_map(|e| match e {
        Expr::ArrowFn { body, .. } => Some(body),
        _ => None,
    });
    for s in ast.stmts.iter().chain(arrow_bodies.flatten()) {
        super::super::hoist_nested_classes_census::count_class_decl_names(s, &mut counts);
    }
    counts.contains_key(NAME)
}

#[cfg(test)]
mod tests {
    use super::{href_arg, inject, unsupported_read, unsupported_write};
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    /// (statements added, whether `URL` is bound at the top level by
    /// the injection)
    fn injected(src: &str) -> (usize, bool) {
        let mut ast = parsed(src);
        let before = ast.stmts.len();
        let user = toplevel_binds(&ast, "URL");
        inject(&mut ast);
        (
            ast.stmts.len() - before,
            toplevel_binds(&ast, "URL") && !user,
        )
    }

    fn parsed(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        parser::parse(src, &tokens).expect("parses")
    }

    #[test]
    fn a_free_read_injects_the_class() {
        assert_eq!(injected("console.log(new URL(\"a:b\").href);\n"), (2, true));
        assert_eq!(injected("console.log(URL.canParse(\"a:b\"));\n"), (2, true));
        // the read through the global object also defines the class on it
        let r = injected("console.log(typeof globalThis.URL);\n");
        assert_eq!(r, (3, true));
    }

    #[test]
    fn no_free_read_injects_nothing() {
        assert_eq!(injected("console.log(1);\n"), (0, false));
        let local = "function f(URL: number) { return URL; }\nf(1);\n";
        assert_eq!(injected(local), (0, false));
        let own = "class URL {}\nconsole.log(new URL());\n";
        assert_eq!(injected(own), (0, false));
        let nested = "function f() { class URL {} return URL; }\nconsole.log(f());\n";
        assert_eq!(injected(nested), (0, false));
    }

    #[test]
    fn only_the_injected_class_refuses_a_setter_write() {
        let mut ast = parsed("const u = new URL(\"a:b\");\nu.pathname = \"x\";\n");
        inject(&mut ast);
        assert!(unsupported_write(&ast, "URL", "pathname").is_some());
        assert!(unsupported_write(&ast, "URL", "origin").is_none());
        assert!(unsupported_write(&ast, "Other", "pathname").is_none());
        assert!(unsupported_read(&ast, "URL", "searchParams").is_some());
        assert!(unsupported_read(&ast, "URL", "pathname").is_none());
        assert!(href_arg(&ast, "__new_URL", "URL"));
        assert!(href_arg(&ast, "__sm_URL__canParse", "URL"));
        assert!(!href_arg(&ast, "f", "URL"));
        let mut own = parsed("class URL { pathname = \"\"; }\nnew URL().pathname = \"x\";\n");
        inject(&mut own);
        assert!(unsupported_write(&own, "URL", "pathname").is_none());
        assert!(unsupported_read(&own, "URL", "searchParams").is_none());
        // a program that spells the helper's name itself is not told apart
        let mut spelled = parsed("const __URL_href = 1;\nconsole.log(new URL(\"a:b\"));\n");
        inject(&mut spelled);
        assert!(unsupported_write(&spelled, "URL", "pathname").is_none());
    }
}
