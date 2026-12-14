//! The host `crypto` object (W3C Web Crypto §10): `getRandomValues`
//! and `randomUUID`, as a TypeScript class over two runtime kernels
//! (`ssa_lower_call_class_synth::crypto`), and `crypto.subtle` (§14)
//! over the kernels of `ssa_lower_call_class_synth::subtle`.
//!
//! `subtle` comes only with a program that also spells the name (as a
//! member, a destructured key or a string): one that uses only
//! `randomUUID` gets neither the class nor a link of torajs-subtle.
//! The key operations (`importKey`, `encrypt`, `decrypt` and the
//! `CryptoKey` class) come only with one that also spells `importKey`
//! (the only way to a key), `encrypt` or `decrypt`: one that only
//! digests reaches no AES code. HMAC (its importKey branch, `sign` and
//! `verify`) comes only with one that also spells `sign` or `verify`:
//! one that only encrypts gets the AES-GCM source unchanged.
//! `generateKey`, `exportKey` and the jwk format each come only with a
//! program that spells that name (they bring the key operations and
//! HMAC too, as a key of either algorithm may reach them); one that
//! spells none gets the source above unchanged.
//!
//! Gated on the name: only a program with a free read of `crypto` (or
//! a read of `globalThis.crypto`) gets the object. A read of a binding
//! the program declares itself (at the top level, a `var` hoisted out
//! of a block, a parameter, a catch binding, a local) is not one. A target whose profile has no OS
//! (freestanding) gets nothing either, so a read there stays the
//! `error[host]` diagnostic the checker gives every host global.

mod export;
mod generate;
mod hmac;
mod jwk;
mod keys;

use super::super::{Ast, Stmt, toplevel_binds};
use crate::check_type_of_ident::host_names;
use keys::{KEY_METHODS, KEY_SRC};

pub(super) const NAME: &str = "crypto";

/// The parts of `subtle` a spelled name asks for, as bits of the mask
/// `inject` takes.
const SUBTLE: u8 = 1;
/// The ways to a key, and the two operations a program may test for
/// before it has one.
const KEYS: u8 = 2;
const HMAC: u8 = 4;
const GENERATE: u8 = 8;
const JWK: u8 = 16;
const EXPORT: u8 = 32;
/// Every part, for a program that may spell any name at run time.
pub(super) const ALL_PARTS: u8 = SUBTLE | KEYS | HMAC | GENERATE | JWK | EXPORT;

/// The parts `name` asks for when the program spells it as a member
/// name or a string; 0 for a name that asks for none.
pub(super) fn spelled(name: &[u8]) -> u8 {
    match name {
        b"subtle" => SUBTLE,
        b"importKey" | b"encrypt" | b"decrypt" => KEYS,
        b"sign" | b"verify" => HMAC,
        b"generateKey" => GENERATE,
        b"jwk" => JWK,
        b"exportKey" => EXPORT,
        _ => 0,
    }
}

/// §14.3.5 `digest`: the WebIDL conversions of both arguments come
/// first (`AlgorithmIdentifier` keeps an object and converts anything
/// else to a string; `BufferSource` is the kernel's TypeError when the
/// algorithm id is 0), then §18.4 normalization (the dictionary's
/// required `name`, its ASCII case-insensitive lookup) and the hash.
/// Every error is a rejection, as for any promise-returning operation.
/// The promise settles before the method returns, so its reactions run
/// in the microtask checkpoint of the current task rather than one
/// queued after the digest.
const SUBTLE_SRC: &str = r#"
class __SubtleCrypto {
  digest(__algorithm: any, __data: any): Promise<any> {
    try {
      let __alg: any = __algorithm;
      if (__algorithm === null || (typeof __algorithm !== "object" && typeof __algorithm !== "function")) {
        __alg = `${__algorithm}`;
      }
      let __bytes: any = __data;
      let __name: string = "";
      if (typeof __alg === "string") {
        __torajs_subtle_digest(0, __data);
        __name = __alg;
      } else {
        // the name's getter and its ToString may run user code that
        // changes the data, so the bytes are copied first
        __bytes = __torajs_subtle_digest(4, __data);
        const __n: any = __alg.name;
        if (__n === undefined) {
          return Promise.reject(new TypeError("Algorithm: name: Missing or not a string"));
        }
        __name = `${__n}`;
      }
      const __id: number = __torajs_subtle_digest_alg(__name);
      if (__id === 0) {
        return Promise.reject(__DOMException_new("Unrecognized algorithm name", "NotSupportedError"));
      }
      return Promise.resolve(__torajs_subtle_digest(__id, __bytes));
    } catch (__e) {
      return Promise.reject(__e);
    }
  }
}
"#;

const SRC: &str = r#"
class __Crypto {
  getRandomValues<T>(__array: T): T {
    const __status: number = __torajs_crypto_random_fill(__array);
    if (__status === 1) {
      throw __DOMException_new("The data argument must be an integer-type TypedArray", "TypeMismatchError");
    }
    if (__status === 2) {
      throw __DOMException_new("The requested length exceeds 65,536 bytes", "QuotaExceededError");
    }
    return __array;
  }
  randomUUID(): string {
    return __torajs_crypto_random_uuid();
  }
}
const crypto: __Crypto = new __Crypto();
"#;

/// `__Crypto`'s `subtle` attribute, a getter on the prototype as a
/// WebIDL readonly attribute is, answering one object ([SameObject]).
const SUBTLE_GETTER: &str = "\n  get subtle(): __SubtleCrypto {\n    return __subtle;\n  }\n";

/// Some read of `crypto` resolves past every scope of the program;
/// `toplevel_binds` also sees through `export`, which the walk's own
/// top-level hoisting does not.
fn read_free(ast: &Ast) -> bool {
    !toplevel_binds(ast, NAME) && super::read_free(ast, NAME)
}

/// The key class, its functions and the SubtleCrypto key methods for
/// the parts in `parts` (which ask for the key operations).
fn key_sources(parts: u8) -> (String, String) {
    let more = parts & (GENERATE | JWK | EXPORT);
    if parts & HMAC == 0 && more == 0 {
        return (KEY_SRC.to_string(), KEY_METHODS.to_string());
    }
    let (mut key_src, mut methods) = (hmac::key_src(KEY_SRC), hmac::key_methods(KEY_METHODS));
    if parts & JWK != 0 {
        (key_src, methods) = jwk::splice(&key_src, &methods);
    }
    if parts & GENERATE != 0 {
        key_src.push_str(generate::FUNCTIONS);
        methods.push_str(generate::METHOD);
    }
    if parts & EXPORT != 0 {
        key_src = export::key_src(&key_src);
        methods.push_str(export::METHOD);
    }
    (key_src, methods)
}

/// Run only for a program that spells `crypto` (the entry scan of
/// `injected_globals`), with the parts of `subtle` its other names ask
/// for (`spelled`); answers whether the object was injected.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast, parts: u8) -> bool {
    if !host_names::available(NAME, host_names::profile(ast)) || !read_free(ast) {
        return false;
    }
    let src = if parts & SUBTLE != 0 {
        let with_getter = SRC.replacen(
            "class __Crypto {",
            &format!("class __Crypto {{{SUBTLE_GETTER}"),
            1,
        );
        let subtle_src = if parts & (KEYS | GENERATE | JWK | EXPORT) != 0 {
            let (key_src, methods) = key_sources(parts);
            let with_keys = SUBTLE_SRC.replacen(
                "class __SubtleCrypto {",
                &format!("class __SubtleCrypto {{{methods}"),
                1,
            );
            format!("{key_src}{with_keys}")
        } else {
            SUBTLE_SRC.to_string()
        };
        format!("{subtle_src}const __subtle: __SubtleCrypto = new __SubtleCrypto();\n{with_getter}")
    } else {
        SRC.to_string()
    };
    let src = super::with_global_property(ast, &src, NAME);
    let tokens = crate::lexer::tokenize(&src).expect("crypto lex");
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let spelled = super::program_spells_declare(ast);
    let offset = crate::parser::parse_into(&src, &tokens, ast).expect("crypto parse");
    super::unrecord_declare(ast, spelled);
    // The parsed spans index this source, not the program's — every
    // consumer slices `ast.source` with them, so they take the (0,0)
    // "no user source" sentinel.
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
    // Front-splice: the binding is initialized before any user
    // statement reads it.
    let injected: Vec<Stmt> = ast.stmts.split_off(offset);
    ast.stmts.splice(0..0, injected);
    true
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    /// (statements before, statements after, whether the class is bound)
    fn injected(src: &str, triple: Option<&str>) -> (usize, usize, bool) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        ast.host_target =
            triple.map(|t| torajs_target::TargetSpec::lookup(t).expect("a triple of the table"));
        let before = ast.stmts.len();
        inject(&mut ast, 0);
        let class = toplevel_binds(&ast, "__Crypto");
        (before, ast.stmts.len(), class)
    }

    #[test]
    fn a_read_injects_the_object() {
        let (before, after, class) = injected("console.log(typeof crypto);\n", None);
        assert_eq!(after, before + 2);
        assert!(class);
    }

    #[test]
    fn no_read_injects_nothing() {
        let (before, after, _) = injected("console.log(1);\n", None);
        assert_eq!(after, before);
    }

    #[test]
    fn a_top_level_binding_of_the_name_wins() {
        for src in [
            "const crypto = 1;\nconsole.log(crypto);\n",
            "function crypto() {}\nconsole.log(crypto);\n",
            "class crypto {}\nconsole.log(crypto);\n",
            "if (true) { var crypto = 1; }\nconsole.log(crypto);\n",
            "for (var crypto of [1]) {}\nconsole.log(crypto);\n",
            "try { var crypto = 1; } catch {}\nconsole.log(crypto);\n",
            "console.log(crypto);\nvar crypto = 1;\n",
            "enum crypto { A }\nconsole.log(crypto.A);\n",
            "export const crypto = 1;\nconsole.log(crypto);\n",
        ] {
            let (before, after, _) = injected(src, None);
            assert_eq!(after, before, "{src}");
        }
    }

    #[test]
    fn a_read_of_a_local_binding_is_not_a_global_read() {
        for src in [
            "function f(crypto: number) { return crypto; }\nconsole.log(f(1));\n",
            "try { throw 1; } catch (crypto) { console.log(crypto); }\n",
            "function g() { let crypto = 1; return crypto; }\nconsole.log(g());\n",
            "const h = (crypto: number) => crypto;\nconsole.log(h(1));\n",
        ] {
            let (before, after, _) = injected(src, None);
            assert_eq!(after, before, "{src}");
        }
    }

    #[test]
    fn a_free_read_beside_a_shadowing_local_injects() {
        let src = "function f(crypto: number) { return crypto; }\n\
                   console.log(f(1), typeof crypto);\n";
        let (before, after, class) = injected(src, None);
        assert_eq!(after, before + 2);
        assert!(class);
    }

    #[test]
    fn only_a_freestanding_target_goes_without() {
        let src = "console.log(crypto.randomUUID());\n";
        let (before, after, _) = injected(src, Some("wasm32-unknown-unknown"));
        assert_eq!(after, before);
        let (before, after, _) = injected(src, Some("wasm32-wasip2"));
        assert_eq!(after, before + 2);
    }

    #[test]
    fn subtle_comes_only_when_asked() {
        let src = "console.log(crypto.randomUUID().length);\n";
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let before = ast.stmts.len();
        inject(&mut ast, super::SUBTLE);
        assert_eq!(ast.stmts.len(), before + 4);
        assert!(toplevel_binds(&ast, "__SubtleCrypto"));
        assert!(!toplevel_binds(&ast, "__CryptoKey"));
    }

    #[test]
    fn keys_add_the_key_class_and_its_functions() {
        let src = "console.log(crypto.randomUUID().length);\n";
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let before = ast.stmts.len();
        inject(&mut ast, super::SUBTLE | super::KEYS);
        assert_eq!(ast.stmts.len(), before + 8);
        assert!(toplevel_binds(&ast, "__CryptoKey"));
        assert!(toplevel_binds(&ast, "__subtle_aes_gcm"));
        assert!(!toplevel_binds(&ast, "__subtle_hmac"));
    }

    #[test]
    fn hmac_adds_its_functions() {
        let src = "console.log(crypto.randomUUID().length);\n";
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let before = ast.stmts.len();
        inject(&mut ast, super::SUBTLE | super::KEYS | super::HMAC);
        assert_eq!(ast.stmts.len(), before + 11);
        assert!(toplevel_binds(&ast, "__subtle_aes_gcm"));
        assert!(toplevel_binds(&ast, "__subtle_import_hmac"));
        assert!(toplevel_binds(&ast, "__subtle_hmac"));
    }

    /// With every part asked for at once, each splice lands exactly once
    /// (no splice eats another's anchor), and the source still parses.
    #[test]
    fn every_splice_lands_once_with_all_parts() {
        use super::{EXPORT, GENERATE, JWK, SUBTLE, key_sources};
        let parts = SUBTLE | GENERATE | JWK | EXPORT;
        let (src, methods) = key_sources(parts);
        for want in [
            "  #usages: any;\n  #ops: string[];\n",
            "  #decrypt: boolean;\n  #sign: boolean;",
            "__usages: string[], __hash: number) {",
            "name: \"HMAC\", hash:",
            "this.#hash = __hash;",
            "    this.#usages = __usages;\n    this.#ops = __usages.slice();\n",
            "static __mac(",
            "static __export(",
            "  static {\n",
            "for (const __u of __k.#ops) {",
            "__bytes = __subtle_jwk_hmac(",
            "function __subtle_import_hmac(",
            "function __subtle_jwk_aes(",
            "function __subtle_generate_hmac(",
            "function __subtle_b64url_encode(",
        ] {
            assert_eq!(src.matches(want).count(), 1, "{want}");
        }
        assert!(src.find("static __export(") < src.find("  static {\n"));
        for want in [
            "return __subtle_import_hmac(",
            "__len * 8, __usages, 0))",
            "__keyData = __subtle_jwk_dict(__keyData);",
            "__bytes = __subtle_jwk_aes(",
            "sign(__algorithm",
            "verify(__algorithm",
            "generateKey(__algorithm",
            "exportKey(__format",
        ] {
            assert_eq!(methods.matches(want).count(), 1, "{want}");
        }
        let program = "console.log(crypto.randomUUID().length);\n";
        let tokens = lexer::tokenize(program).expect("lexes");
        let mut ast: Ast = parser::parse(program, &tokens).expect("parses");
        assert!(inject(&mut ast, parts));
        for name in [
            "__CryptoKey",
            "__SubtleCrypto",
            "__subtle_jwk_aes",
            "__subtle_generate_hmac",
        ] {
            assert!(toplevel_binds(&ast, name), "{name}");
        }
    }

    #[test]
    fn generate_jwk_and_export_each_add_their_functions_and_hmac() {
        use super::{EXPORT, GENERATE, JWK, SUBTLE, spelled};
        assert_eq!(spelled(b"generateKey"), GENERATE);
        assert_eq!(spelled(b"digest"), 0);
        for (part, name) in [
            (GENERATE, "__subtle_generate_hmac"),
            (JWK, "__subtle_jwk_aes"),
            (EXPORT, "__subtle_b64url_encode"),
        ] {
            let src = "console.log(crypto.randomUUID().length);\n";
            let tokens = lexer::tokenize(src).expect("lexes");
            let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
            inject(&mut ast, SUBTLE | part);
            assert!(toplevel_binds(&ast, "__CryptoKey"), "{name}");
            assert!(toplevel_binds(&ast, "__subtle_hmac"), "{name}");
            for other in [
                "__subtle_generate_hmac",
                "__subtle_jwk_aes",
                "__subtle_b64url_encode",
            ] {
                assert_eq!(toplevel_binds(&ast, other), other == name, "{name}");
            }
        }
    }
}
