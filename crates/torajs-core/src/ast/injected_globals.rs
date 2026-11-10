//! The global object's side of a WinterTC name the program gets as
//! injected TypeScript (`crypto`, `DOMException`, `URL`,
//! `URLSearchParams`, `TextEncoder`, `TextDecoder`, `fetch`, `atob`,
//! `btoa`, `navigator`, `structuredClone`): the injection is a top-level
//! binding, not a property of the global object.
//!
//! - `globalThis.<name>` becomes the bare name in the G1 desugar
//!   (`globalthis_member`), so a program that reads the name only
//!   through the global object still needs the injection.
//! - Every other use of the global object as a value (`"crypto" in
//!   globalThis`, a computed read, a member read the G1 desugar keeps
//!   because a declaration of the name is in scope) reaches the
//!   runtime object, so the injected binding is also defined on it.

use std::collections::HashSet;

use super::{Ast, Expr, ExprId, Stmt};
use crate::globals_table::is_known_builtin_global;

mod text_codec;

const GLOBAL: &str = "globalThis";

/// Injects `crypto` (with `crypto.subtle` only for a program that also
/// spells `subtle`, and its key operations only for one that also spells
/// `importKey`, `encrypt` or `decrypt`), `DOMException`, `URL`,
/// `URLSearchParams`, `TextEncoder`, `TextDecoder`, `atob`, `btoa`,
/// `navigator` and `structuredClone` for a program that reads them, and
/// `fetch` for one that reads it as a value. Runs on every build, so the
/// entry is one arena scan that allocates nothing; a program that spells
/// none of the names goes no further.
pub fn inject_web_globals(ast: &mut Ast) {
    use text_codec::{DECODER, ENCODER};
    let (mut crypto, mut dom, mut url, mut params) = (false, false, false, false);
    let (mut subtle, mut keys) = (false, false);
    let mut params_spelled = false;
    let mut fetch = false;
    let (mut enc, mut dec) = (false, false);
    let (mut atob, mut btoa, mut navigator) = (false, false, false);
    let mut sclone = false;
    // the program's own expressions come before any injected source's
    let program_exprs = ast.exprs.len();
    for e in &ast.exprs {
        let n = match e {
            Expr::Ident(n) | Expr::Member { name: n, .. } | Expr::New { class_name: n, .. } => n,
            // a computed key may read `searchParams` by this string
            Expr::String(s) if s == url::SEARCH_PARAMS => {
                params = true;
                continue;
            }
            // and `crypto["subtle"]` by this one
            Expr::String(s) if s == inject_crypto::SUBTLE => {
                subtle = true;
                continue;
            }
            Expr::String(s) if inject_crypto::KEY_NAMES.iter().any(|&k| s == k) => {
                keys = true;
                continue;
            }
            _ => continue,
        };
        match n.as_str() {
            inject_crypto::NAME if !matches!(e, Expr::New { .. }) => crypto = true,
            inject_dom_exception::NAME | inject_dom_exception::FACTORY => dom = true,
            url::NAME | url::HIDDEN => url = true,
            url::PARAMS => (params, params_spelled) = (true, true),
            url::HIDDEN_PARAMS => params = true,
            url::SEARCH_PARAMS if matches!(e, Expr::Member { .. }) => params = true,
            inject_crypto::SUBTLE if matches!(e, Expr::Member { .. }) => subtle = true,
            n if matches!(e, Expr::Member { .. }) && inject_crypto::KEY_NAMES.contains(&n) => {
                keys = true
            }
            n if n == ENCODER.name || n == ENCODER.hidden => enc = true,
            n if n == DECODER.name || n == DECODER.hidden => dec = true,
            inject_fetch::NAME if !matches!(e, Expr::New { .. }) => fetch = true,
            inject_base64::ATOB => atob = true,
            inject_base64::BTOA => btoa = true,
            inject_navigator::NAME => navigator = true,
            inject_structured_clone::NAME => sclone = true,
            _ => {}
        }
    }
    // the injected crypto object calls the DOMException factory
    if crypto && inject_crypto::inject(ast, subtle, subtle && keys) {
        dom = true;
    }
    // both functions throw through the DOMException factory
    if atob && inject_base64::inject(ast, inject_base64::ATOB) {
        dom = true;
    }
    if btoa && inject_base64::inject(ast, inject_base64::BTOA) {
        dom = true;
    }
    // a value it cannot clone is a DataCloneError
    if sclone && inject_structured_clone::inject(ast, program_exprs) {
        dom = true;
    }
    if dom {
        inject_dom_exception::inject(ast);
    }
    if url || params {
        url::inject(ast, params, params_spelled);
    }
    if enc {
        text_codec::inject(ast, &ENCODER);
    }
    if dec {
        text_codec::inject(ast, &DECODER);
    }
    if fetch {
        inject_fetch::inject(ast);
    }
    if navigator {
        inject_navigator::inject(ast);
    }
}

/// Some `globalThis.<name>` member read is in the program.
pub(super) fn reads_through_global_object(ast: &Ast, name: &str) -> bool {
    (ast.exprs.iter()).any(|e| match e {
        Expr::Member { obj, name: n } => {
            n == name && matches!(ast.get_expr(*obj), Expr::Ident(g) if g == GLOBAL)
        }
        _ => false,
    })
}

/// Some class declaration anywhere in the program is named `name`: a
/// nested one is hoisted to the top level later, where it would
/// collide with an injected class of that name.
pub(super) fn declares_class(ast: &Ast, name: &str) -> bool {
    let mut counts = std::collections::HashMap::new();
    let arrow_bodies = ast.exprs.iter().filter_map(|e| match e {
        Expr::ArrowFn { body, .. } => Some(body),
        _ => None,
    });
    for s in ast.stmts.iter().chain(arrow_bodies.flatten()) {
        super::hoist_nested_classes_census::count_class_decl_names(s, &mut counts);
    }
    counts.contains_key(name)
}

/// Parses `src` into the program and moves its statements ahead of the
/// first user statement, so the bindings are initialized before any
/// user statement reads them. `what` names the source in a parse
/// failure, which is a compiler bug.
pub(super) fn parse_in_front(ast: &mut Ast, src: &str, what: &str) {
    let tokens = crate::lexer::tokenize(src).unwrap_or_else(|e| panic!("{what} lex: {e:?}"));
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let spelled = program_spells_declare(ast);
    let offset = crate::parser::parse_into(src, &tokens, ast)
        .unwrap_or_else(|e| panic!("{what} parse: {e:?}"));
    unrecord_declare(ast, spelled);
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

/// The kernel that defines a property on the global object.
const DECLARE: &str = "__torajs_global_fn_declare";

/// `src`, followed by the statement that defines `name` on the global
/// object when the program uses the global object as a value other
/// than as the object of a known built-in's member read, which the G1
/// desugar turns into the bare name.
pub(super) fn with_global_property(ast: &Ast, src: &str, name: &str) -> String {
    with_global_property_as(ast, src, name, name)
}

/// [`with_global_property`] for a class `src` declares as `class`.
pub(super) fn with_global_property_as(ast: &Ast, src: &str, name: &str, class: &str) -> String {
    let mut rewritten: HashSet<ExprId> = HashSet::new();
    for e in &ast.exprs {
        if let Expr::Member { obj, name: n } = e
            && is_known_builtin_global(n)
        {
            rewritten.insert(*obj);
        }
    }
    let value_use = (ast.exprs.iter().enumerate()).any(|(i, e)| {
        matches!(e, Expr::Ident(g) if g == GLOBAL) && !rewritten.contains(&ExprId(i as u32))
    });
    if value_use {
        with_declared_property_as(src, name, class)
    } else {
        src.to_string()
    }
}

/// `src`, followed by the statement that defines `name` on the global
/// object.
pub(super) fn with_declared_property(src: &str, name: &str) -> String {
    with_declared_property_as(src, name, name)
}

/// [`with_declared_property`] for a class `src` declares as `class`.
fn with_declared_property_as(src: &str, name: &str, class: &str) -> String {
    format!("{src}{DECLARE}(\"{name}\", {class});\n")
}

/// Whether the program text itself spells the kernel's name. Asked
/// before the injected source is parsed: parsing records every
/// `__`-prefixed spelling of that source as one the program wrote, and
/// a program-written name the program never declares is an
/// unresolvable reference, where the kernel's name must stay the
/// synthesized call it is.
pub(super) fn program_spells_declare(ast: &Ast) -> bool {
    ast.source_dunder_idents.contains(DECLARE)
}

/// Undoes the parse's record of the kernel's name, unless the program
/// spelled it (see [`program_spells_declare`]).
pub(super) fn unrecord_declare(ast: &mut Ast, program_spelled: bool) {
    if !program_spelled {
        ast.source_dunder_idents.remove(DECLARE);
    }
}

/// Parses the injected TypeScript `src` into `ast` and moves its
/// statements in front of the program's, so every binding it makes is
/// initialized before a program statement reads it.
pub(super) fn splice_in_front(ast: &mut Ast, src: &str) {
    let tokens = crate::lexer::tokenize(src).expect("injected source lexes");
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let spelled = program_spells_declare(ast);
    let offset = crate::parser::parse_into(src, &tokens, ast).expect("injected source parses");
    unrecord_declare(ast, spelled);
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

mod inject_base64;
mod inject_crypto;
mod inject_dom_exception;
mod inject_fetch;
mod inject_navigator;
mod inject_structured_clone;
pub(in crate::ast) use inject_fetch::written as fetch_written;
mod structured_clone_src;
pub(crate) mod url;
mod url_hidden;
mod url_init;
mod url_src;

#[cfg(test)]
mod tests {
    use super::inject_web_globals;
    use crate::ast::Ast;
    use crate::{lexer, parser};

    fn parsed(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        parser::parse(src, &tokens).expect("parses")
    }

    #[test]
    fn a_program_spelling_neither_name_is_left_alone() {
        for src in [
            "console.log(1);\n",
            "const c = { cryptoKey: 1 };\nconsole.log(c.cryptoKey, \"crypto\");\n",
        ] {
            let mut ast = parsed(src);
            let before = format!("{ast:?}");
            inject_web_globals(&mut ast);
            assert_eq!(format!("{ast:?}"), before, "{src}");
        }
    }

    #[test]
    fn a_read_of_crypto_brings_both() {
        let mut ast = parsed("console.log(typeof crypto);\n");
        inject_web_globals(&mut ast);
        assert!(crate::ast::toplevel_binds(&ast, "crypto"));
        assert!(crate::ast::toplevel_binds(&ast, "DOMException"));
    }

    #[test]
    fn subtle_comes_with_any_spelling_of_the_name() {
        for (src, want) in [
            ("console.log(crypto.randomUUID().length);\n", false),
            ("console.log(typeof crypto.subtle);\n", true),
            (
                "const { subtle } = crypto;\nconsole.log(typeof subtle);\n",
                true,
            ),
            ("console.log(typeof crypto[\"subtle\"]);\n", true),
        ] {
            let mut ast = parsed(src);
            inject_web_globals(&mut ast);
            assert!(crate::ast::toplevel_binds(&ast, "crypto"), "{src}");
            assert_eq!(
                crate::ast::toplevel_binds(&ast, "__SubtleCrypto"),
                want,
                "{src}"
            );
        }
    }

    #[test]
    fn keys_come_only_with_import_key() {
        for (src, want) in [
            ("console.log(typeof crypto.subtle.digest);\n", false),
            ("console.log(typeof crypto.subtle.importKey);\n", true),
            ("console.log(typeof crypto.subtle.encrypt);\n", true),
            (
                "const s = crypto.subtle;\nconsole.log(typeof s[\"importKey\"]);\n",
                true,
            ),
            (
                "const { importKey } = crypto.subtle;\nconsole.log(typeof importKey);\n",
                true,
            ),
            // no subtle, no key operations
            (
                "const o = { importKey: 1 };\nconsole.log(crypto.randomUUID().length, o.importKey);\n",
                false,
            ),
        ] {
            let mut ast = parsed(src);
            inject_web_globals(&mut ast);
            assert!(crate::ast::toplevel_binds(&ast, "crypto"), "{src}");
            assert_eq!(
                crate::ast::toplevel_binds(&ast, "__CryptoKey"),
                want,
                "{src}"
            );
        }
    }
}
