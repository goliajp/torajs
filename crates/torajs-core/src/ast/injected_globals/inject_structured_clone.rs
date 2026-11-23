//! `structuredClone(value, options)` (HTML §8.10, WinterTC Minimum
//! Common API) as the injected TypeScript of
//! [`super::structured_clone_src`].
//!
//! The function is generic, `structuredClone<T>(value: T, ...): T` as
//! TypeScript's own declaration spells it, so a call whose argument has
//! a type the clone crosses back into keeps that type
//! (`check_type_of_call_generic_ident::clone_face`); every other call
//! answers `any`.
//!
//! Injected for a program with a free read of `structuredClone` (or of
//! `globalThis.structuredClone`); a top-level binding of the name is
//! the program's own.

use super::super::{Ast, Expr, toplevel_binds};
use crate::check_type_of_call_generic_ident::clone_face;

pub(super) const NAME: &str = clone_face::NAME;

/// Some read of `structuredClone` resolves past every scope of the
/// program; `toplevel_binds` also sees through `export`, which the
/// walk's own top-level hoisting does not.
pub(super) fn read_free(ast: &Ast) -> bool {
    !toplevel_binds(ast, NAME) && super::read_free(ast, NAME)
}

/// Run only for a program that spells `structuredClone` (the entry scan
/// of `injected_globals`), whose own expressions are the first
/// `program_exprs` of the arena; `platform` names the injected classes
/// whose instances are a DataCloneError, and `copy` is the walk's line
/// for the injected classes it copies; `walk` asks for the walk
/// whatever the program reads (an injected `MessagePort` copies a
/// message with it), and the function itself comes only with a read.
/// Answers whether the walk was injected, which then needs the
/// DOMException factory.
#[inline(never)]
pub(super) fn inject(
    ast: &mut Ast,
    program_exprs: usize,
    platform: &[&str],
    copy: &str,
    walk: bool,
) -> bool {
    let public = read_free(ast);
    if !public && !walk {
        return false;
    }
    let (regexp, string_object) = makes(ast, program_exprs);
    let src = source(platform, copy, public, regexp, string_object);
    let src = if public {
        super::with_global_property(ast, &src, NAME)
    } else {
        src
    };
    super::parse_in_front(ast, &src, NAME);
    true
}

/// The walk's source with its copies built in place, before the
/// function is put on the global object.
fn source(
    platform: &[&str],
    copy: &str,
    public: bool,
    regexp: bool,
    string_object: bool,
) -> String {
    use super::structured_clone_src as sc;
    let tests: String = platform
        .iter()
        .map(|c| format!(" ||\n    v instanceof {c}"))
        .collect();
    let fill = |template: &str| sc::fill(template, &sc::DIRECT);
    [
        fill(sc::SRC)
            .replace("$PLATFORM", &tests)
            .replace("$COPY", copy),
        (if public { sc::PUBLIC } else { "" }).to_string(),
        if regexp {
            fill(sc::REGEXP)
        } else {
            sc::REGEXP_NONE.to_string()
        },
        if string_object {
            fill(sc::STRING_OBJECT)
        } else {
            sc::STRING_OBJECT_NONE.to_string()
        },
    ]
    .concat()
}

/// Whether the program has a way to make (a RegExp, a String object).
///
/// A RegExp: a regular expression literal or any read of `RegExp`.
///
/// A String object comes from ToObject of a string reaching the
/// program, or from the String constructor reached as a value. These
/// count:
/// - any read of `Reflect` (`construct`, `apply`);
/// - a read of `Object` other than as the receiver of one of
///   [`OBJECT_STATICS`] (a call `Object(s)`, `new Object(s)`,
///   `Object.assign(s)`, `Object.prototype`, an alias);
/// - a read of `String` other than as a callee or the receiver of a
///   static answering a primitive (`new String`, `extends String`, an
///   alias, `String.prototype`);
/// - a member or computed member naming one of the three;
/// - a read of `call`, `apply` or `bind`, which hands a builtin method
///   that runs ToObject on its receiver (`({}).valueOf.call(s)`,
///   `[].concat.call(s)`) a string receiver, and a sloppy-mode function
///   one it boxes;
/// - a read of `this` with a read of `prototype` or `__proto__`: a
///   sloppy-mode method put on a prototype boxes a string receiver.
///
/// A name built at run time (`globalThis["Str" + "ing"]`) is not seen.
fn makes(ast: &Ast, program_exprs: usize) -> (bool, bool) {
    let (mut regexp, mut string_object) = (false, false);
    let (mut this, mut proto) = (false, false);
    // the reads of `Object` / `String` the walk lets pass
    let mut quiet = vec![false; ast.exprs.len()];
    for e in &ast.exprs {
        match e {
            Expr::Member { obj, name } if OBJECT_STATICS.contains(&name.as_str()) => {
                if matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Object") {
                    quiet[obj.0 as usize] = true;
                }
            }
            Expr::Member { obj, name } if STRING_STATICS.contains(&name.as_str()) => {
                if matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "String") {
                    quiet[obj.0 as usize] = true;
                }
            }
            Expr::Call { callee, .. } => {
                if matches!(ast.get_expr(*callee), Expr::Ident(n) if n == "String") {
                    quiet[callee.0 as usize] = true;
                }
            }
            _ => {}
        }
    }
    // what an injected source reads is no way of the program's
    for (i, e) in ast.exprs[..program_exprs].iter().enumerate() {
        match e {
            Expr::Regex { .. } => regexp = true,
            Expr::Ident(n) | Expr::Member { name: n, .. } if n == "RegExp" => regexp = true,
            Expr::New { class_name, .. } if class_name == "RegExp" => regexp = true,
            Expr::Ident(n) if (n == "Object" || n == "String") && !quiet[i] => string_object = true,
            Expr::Ident(n) | Expr::Member { name: n, .. } if n == "Reflect" => string_object = true,
            Expr::Member { name: n, .. } if n == "Object" || n == "String" => string_object = true,
            Expr::New { class_name, .. } if class_name == "String" || class_name == "Object" => {
                string_object = true
            }
            Expr::Index { index, .. } => match ast.get_expr(*index) {
                Expr::String(s) if s == "RegExp" => regexp = true,
                Expr::String(s) if s == "Object" || s == "String" || s == "Reflect" => {
                    string_object = true
                }
                _ => {}
            },
            Expr::Member { name: n, .. } if n == "call" || n == "apply" || n == "bind" => {
                string_object = true
            }
            Expr::Member { name: n, .. } if n == "prototype" || n == "__proto__" => proto = true,
            Expr::This => this = true,
            _ => {}
        }
    }
    (regexp, string_object || (this && proto))
}

/// `Object.<name>` reads that hand back no ToObject of their argument.
const OBJECT_STATICS: &[&str] = &[
    "keys",
    "values",
    "entries",
    "freeze",
    "isFrozen",
    "seal",
    "isSealed",
    "create",
    "defineProperty",
    "defineProperties",
    "getOwnPropertyNames",
    "getOwnPropertyDescriptor",
    "getOwnPropertyDescriptors",
    "getOwnPropertySymbols",
    "setPrototypeOf",
    "is",
    "hasOwn",
    "fromEntries",
    "groupBy",
    "preventExtensions",
    "isExtensible",
];

/// `String.<name>` reads that answer a primitive.
const STRING_STATICS: &[&str] = &["fromCharCode", "fromCodePoint", "raw"];

#[cfg(test)]
mod frozen_tests;

#[cfg(test)]
mod tests {
    use super::{NAME, inject, makes};
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let n = ast.exprs.len();
        let done = inject(&mut ast, n, &[], "", false);
        assert_eq!(done, done && toplevel_binds(&ast, NAME));
        done
    }

    #[test]
    fn a_free_read_injects_the_function() {
        assert!(injected("console.log(structuredClone({ a: 1 }));\n"));
        assert!(injected(
            "console.log(typeof globalThis.structuredClone);\n"
        ));
    }

    #[test]
    fn no_free_read_injects_nothing() {
        assert!(!injected("console.log(1);\n"));
        let own = "function structuredClone(v: number) { return v; }\nstructuredClone(1);\n";
        assert!(!injected(own));
        let local = "function f(structuredClone: number) { return structuredClone; }\nf(1);\n";
        assert!(!injected(local));
    }

    #[test]
    fn regexp_and_string_object_copies_follow_the_program() {
        let seen = |src: &str| {
            let tokens = lexer::tokenize(src).expect("lexes");
            let ast = parser::parse(src, &tokens).expect("parses");
            makes(&ast, ast.exprs.len())
        };
        assert_eq!(seen("structuredClone({ a: 1 });\n"), (false, false));
        assert_eq!(seen("structuredClone(/a/g);\n"), (true, false));
        assert_eq!(seen("structuredClone(new RegExp(\"a\"));\n"), (true, false));
        assert_eq!(seen("structuredClone(new String(\"a\"));\n"), (false, true));
        assert_eq!(seen("structuredClone(Object(\"a\"));\n"), (false, true));
        let string_objects = [
            "structuredClone(new Object(\"a\"));\n",
            "structuredClone(Object.assign(\"a\"));\n",
            "structuredClone(Object.prototype.valueOf.call(\"a\"));\n",
            "class S extends String {}\nstructuredClone(new S(\"a\"));\n",
            "const O = Object;\nstructuredClone(O(\"a\"));\n",
            "structuredClone(globalThis.Object(\"a\"));\n",
            "structuredClone((globalThis as any)[\"String\"]);\n",
            "function f(this: any) { return this; }\nstructuredClone(f.call(\"a\"));\n",
            "structuredClone(({}).valueOf.call(\"a\"));\n",
            "const p: any = Object.getPrototypeOf(\"\");\np.m = function () { return this; };\n\
             structuredClone((\"a\" as any).m());\n",
        ];
        for src in string_objects {
            assert_eq!(seen(src), (false, true), "{src}");
        }
        let none =
            "structuredClone([Object.keys({ a: 1 }), String(1), String.fromCharCode(65)]);\n";
        assert_eq!(seen(none), (false, false));
        let class_this = "class P { x = 1; get() { return this.x; } }\nstructuredClone(new P());\n";
        assert_eq!(seen(class_this), (false, false));
        assert_eq!(
            seen("structuredClone((globalThis as any)[\"RegExp\"]);\n"),
            (true, false)
        );
    }
}
