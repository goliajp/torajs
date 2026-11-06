//! `TextEncoder` and `TextDecoder` (WHATWG Encoding §8.1, §8.2) as
//! TypeScript classes over the torajs-buffer kernels
//! (`ssa_lower_call_class_synth::text_codec`). The decoder speaks UTF-8
//! alone: any other label is a RangeError.
//!
//! The IDL attributes (`encoding`, `fatal`, `ignoreBOM`) are enumerable
//! getters on the prototype over private fields (WebIDL §3.7.6), the
//! operations are enumerable methods (§3.7.7), both in the IDL's
//! declaration order, which is the order `Object.keys` of the
//! prototype answers, and
//! `Symbol.toStringTag` is a read-only, non-enumerable, configurable
//! data property of the prototype (§3.7.3). A decoder keeps its stream
//! state in a private six-byte array the decode kernel reads and
//! writes back. An options argument converts as a WebIDL dictionary:
//! a primitive other than null / undefined is a TypeError, and the
//! members are read through ToBoolean before the label is checked.
//!
//! Each class is injected for a program with a free read of its name
//! (or of `globalThis.<name>`), and for the `util` module, which
//! re-exports it through the hidden binding [`Iface::hidden`]. Where
//! the program binds the name itself (a declaration, or that
//! re-export imported by name), the class is a class expression held
//! by the hidden binding, so it keeps its own name. Where nothing can
//! observe what the hidden binding holds (`observed`), it holds
//! `undefined`, so `import util from "node:util"` alone pays for
//! neither class.

use crate::ast::{Ast, Expr, toplevel_binds};

mod observed;

/// One of the two classes.
pub(super) struct Iface {
    pub(super) name: &'static str,
    /// The binding the `util` module reads.
    pub(super) hidden: &'static str,
    /// The class body, from its opening brace.
    body: &'static str,
}

pub(super) const ENCODER: Iface = Iface {
    name: "TextEncoder",
    hidden: "__TextEncoder",
    body: r#"{
  #encoding: string = "utf-8";
  get encoding(): string {
    return this.#encoding;
  }
  encode(input: string = ""): any {
    return __torajs_text_encode(input);
  }
  encodeInto(source: string, destination: any): { read: number; written: number } {
    const read: number = __torajs_text_encode_into(source, destination);
    return { read: read, written: __torajs_text_encoded_len(source, read) };
  }
  static {
    for (const n of ["encoding", "encode", "encodeInto"]) {
      Object.defineProperty(TextEncoder.prototype, n, { enumerable: true });
    }
    Object.defineProperty(TextEncoder.prototype, Symbol.toStringTag, {
      value: "TextEncoder",
      configurable: true,
    });
  }
}"#,
};

pub(super) const DECODER: Iface = Iface {
    name: "TextDecoder",
    hidden: "__TextDecoder",
    body: r#"{
  #encoding: string = "utf-8";
  #fatal: boolean;
  #ignoreBOM: boolean;
  #state: any = new Uint8Array(6);
  constructor(label: string = "utf-8", options?: any) {
    if (options != null && typeof options !== "object" && typeof options !== "function") {
      throw new TypeError("The \"options\" argument must be of type object.");
    }
    this.#fatal = options != null && options.fatal ? true : false;
    this.#ignoreBOM = options != null && options.ignoreBOM ? true : false;
    if (!__torajs_text_label_is_utf8(label)) {
      throw new RangeError("Unsupported encoding label \"" + label + "\"");
    }
  }
  decode(input?: any, options?: any): string {
    const stream: boolean = options != null && options.stream ? true : false;
    const flags: number = (this.#fatal ? 1 : 0) + (this.#ignoreBOM ? 2 : 0) + (stream ? 4 : 0);
    return __torajs_text_decode(input, this.#state, flags);
  }
  get encoding(): string {
    return this.#encoding;
  }
  get fatal(): boolean {
    return this.#fatal;
  }
  get ignoreBOM(): boolean {
    return this.#ignoreBOM;
  }
  static {
    for (const n of ["decode", "encoding", "fatal", "ignoreBOM"]) {
      Object.defineProperty(TextDecoder.prototype, n, { enumerable: true });
    }
    Object.defineProperty(TextDecoder.prototype, Symbol.toStringTag, {
      value: "TextDecoder",
      configurable: true,
    });
  }
}"#,
};

/// Run only for a program that spells the class's name or its hidden
/// binding (the entry scan of `injected_globals`).
#[inline(never)]
pub(super) fn inject(ast: &mut Ast, iface: &Iface) {
    let hidden = (ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == iface.hidden));
    let own = toplevel_binds(ast, iface.name) || super::declares_class(ast, iface.name);
    let free = !own && read_free(ast, iface.name);
    if !hidden && !free {
        return;
    }
    let (name, body) = (iface.name, iface.body);
    let src = if free {
        let mut src = format!("class {name} {body}\n");
        if hidden {
            src.push_str(&format!("const {} = {name};\n", iface.hidden));
        }
        super::with_global_property(ast, &src, name)
    } else if observed::observed(ast, iface.hidden, name) {
        format!("const {} = class {name} {body};\n", iface.hidden)
    } else {
        // the `util` module's body reads the binding, and nothing reads
        // what it holds
        format!("const {}: any = undefined;\n", iface.hidden)
    };
    super::parse_in_front(ast, &src, name);
}

/// Some read of `name` resolves past every scope of the program.
fn read_free(ast: &Ast, name: &str) -> bool {
    super::reads_through_global_object(ast, name)
        || (crate::ast::free_vars::free_vars_of_body(ast, &[], &ast.stmts).iter())
            .any(|n| n == name)
}

#[cfg(test)]
mod tests {
    use super::{DECODER, ENCODER, inject};
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    /// (statements added, whether the name / the hidden binding is
    /// bound at the top level)
    fn injected(src: &str, iface: &super::Iface) -> (usize, bool, bool) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let before = ast.stmts.len();
        let user = toplevel_binds(&ast, iface.name);
        inject(&mut ast, iface);
        (
            ast.stmts.len() - before,
            toplevel_binds(&ast, iface.name) && !user,
            toplevel_binds(&ast, iface.hidden),
        )
    }

    #[test]
    fn a_free_read_injects_the_class() {
        let r = injected("console.log(new TextEncoder().encode(\"a\"));\n", &ENCODER);
        assert_eq!(r, (1, true, false));
        let r = injected("console.log(typeof globalThis.TextDecoder);\n", &DECODER);
        assert_eq!(r, (2, true, false));
    }

    #[test]
    fn no_read_injects_nothing() {
        assert_eq!(injected("console.log(1);\n", &ENCODER), (0, false, false));
        let local = "function f(TextDecoder: number) { return TextDecoder; }\nf(1);\n";
        assert_eq!(injected(local, &DECODER), (0, false, false));
        let own = "class TextEncoder {}\nconsole.log(new TextEncoder());\n";
        assert_eq!(injected(own, &ENCODER), (0, false, false));
    }

    #[test]
    fn the_hidden_binding_holds_the_class() {
        // the util re-export imported by name: the program binds the name
        let src = "const TextEncoder = __TextEncoder;\nnew TextEncoder();\n";
        assert_eq!(injected(src, &ENCODER), (2, false, true));
        // beside a free read, the hidden binding names the class
        let src = "const u = __TextDecoder;\nconsole.log(new TextDecoder(), u);\n";
        assert_eq!(injected(src, &DECODER), (2, true, true));
        // nothing reads what the util module holds
        let src = "const __util_TextEncoder = __TextEncoder;\nconsole.log(1);\n";
        assert_eq!(injected(src, &ENCODER), (1, false, true));
    }
}
