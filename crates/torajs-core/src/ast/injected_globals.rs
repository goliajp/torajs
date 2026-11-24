//! The global object's side of a WinterTC name the program gets as
//! injected TypeScript (`crypto`, `DOMException`, `URL`,
//! `URLSearchParams`, `TextEncoder`, `TextDecoder`, `Headers`, `Response`,
//! `Request`, `URLPattern`, `fetch`, `atob`, `btoa`, `navigator`, `structuredClone`, `Event`,
//! `CustomEvent`, `ErrorEvent`, `PromiseRejectionEvent`, `EventTarget`,
//! `AbortSignal`, `AbortController`, `MessageEvent`, `MessagePort`,
//! `MessageChannel`, `Blob`, `File`, the WHATWG Streams classes,
//! `reportError` and the global object's event surface): the
//! injection is a top-level binding, not a property of the global
//! object.
//! `crypto.subtle` comes only with a program that also spells `subtle`,
//! its key operations only with one that also spells `importKey`,
//! `encrypt`, `decrypt`, `generateKey`, `exportKey` or `jwk`, and HMAC
//! only with one that then also spells `sign` or `verify` (or one of the
//! last three).
//!
//! - `globalThis.<name>` becomes the bare name in the G1 desugar
//!   (`globalthis_member`), so a program that reads the name only
//!   through the global object still needs the injection.
//! - Every other use of the global object as a value (`"crypto" in
//!   globalThis`, a computed read, a member read the G1 desugar keeps
//!   because a declaration of the name is in scope) reaches the
//!   runtime object, so the injected binding is also defined on it.

use super::{Ast, Expr, Stmt};
pub(super) use global_reach::global_value_use;

mod text_codec;

const GLOBAL: &str = "globalThis";

/// Injects each name the module doc lists for a program that reads it.
/// Runs on every build, so the entry is one arena scan that allocates
/// nothing; a program that spells none of the names goes no further.
pub fn inject_web_globals(ast: &mut Ast, types: super::StreamTypeNames) {
    use text_codec::{DECODER, ENCODER};
    let (mut crypto, mut dom, mut url, mut params) = (false, false, false, false);
    let mut subtle_parts = 0u8;
    let mut params_spelled = false;
    let (mut fetch, mut headers, mut response) = (false, false, false);
    let (mut enc, mut dec) = (false, false);
    let (mut atob, mut btoa, mut navigator) = (false, false, false);
    let (mut sclone, mut event, mut blob) = (false, false, false);
    let (mut perf, mut form, mut streams, mut request) = (false, false, false, false);
    let mut message = false;
    let mut pattern = false;
    // the program's own expressions come before any injected source's
    let program_exprs = ast.exprs.len();
    for e in &ast.exprs {
        let n = match e {
            Expr::Ident(n) | Expr::Member { name: n, .. } | Expr::New { class_name: n, .. } => n,
            // a computed key may read `searchParams` by this string, and
            // `crypto["subtle"]` (or a key operation, or a format) by the
            // strings `spelled` knows
            Expr::String(s) => {
                params |= s == url::SEARCH_PARAMS;
                subtle_parts |= inject_crypto::spelled(s.as_bytes());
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
            n if matches!(e, Expr::Member { .. }) && inject_crypto::spelled(n.as_bytes()) != 0 => {
                subtle_parts |= inject_crypto::spelled(n.as_bytes())
            }
            n if n == ENCODER.name || n == ENCODER.hidden => enc = true,
            n if n == DECODER.name || n == DECODER.hidden => dec = true,
            headers::NAME => headers = true,
            response::NAME => response = true,
            inject_request::NAME => request = true,
            inject_url_pattern::NAME => pattern = true,
            inject_fetch::NAME if !matches!(e, Expr::New { .. }) => fetch = true,
            inject_base64::ATOB => atob = true,
            inject_base64::BTOA => btoa = true,
            inject_navigator::NAME => navigator = true,
            inject_performance::NAME
            | inject_performance::timing::ENTRY
            | inject_performance::timing::MARK
            | inject_performance::timing::MEASURE => perf = true,
            inject_structured_clone::NAME => sclone = true,
            inject_event::EVENT
            | inject_event::TARGET
            | inject_event::SIGNAL
            | inject_event::CONTROLLER
            | inject_event::CUSTOM
            | inject_event::ERROR
            | inject_event::REJECTION => event = true,
            n if global_events::NAMES.contains(&n) => event = true,
            inject_message::CHANNEL | inject_message::PORT | inject_message::EVENT => {
                message = true
            }
            inject_blob::BLOB | inject_blob::FILE => blob = true,
            inject_form_data::NAME => form = true,
            n if inject_streams::spelled(n) => streams = true,
            _ => {}
        }
    }
    let lean = (fetch && !response && !headers)
        .then(|| fetch_demand::lean(ast))
        .flatten();
    let direct = fetch.then(|| fetch_direct::direct(ast)).flatten();
    // the calls answer the native response cell, and nothing is injected
    let native = fetch && fetch_native::native(ast, direct.as_ref());
    // the injected crypto object calls the DOMException factory
    if crypto && inject_crypto::inject(ast, subtle_parts) {
        dom = true;
    }
    // both functions throw through the DOMException factory
    if atob && inject_base64::inject(ast, inject_base64::ATOB) {
        dom = true;
    }
    if btoa && inject_base64::inject(ast, inject_base64::BTOA) {
        dom = true;
    }
    // User Timing throws through the DOMException factory and clones
    // a mark's detail through `structuredClone`
    let timing = perf && inject_performance::inject(ast);
    dom |= timing;
    // the injected event and abort classes build DOMExceptions through
    // the factory
    let (mut platform, mut signal) = (Vec::new(), None);
    // a Request's signal is an AbortSignal, and so is a writable
    // stream controller's
    let abort = (request && inject_request::wants_signal(ast))
        || (streams && inject_streams::wants_signal(ast));
    let message = message.then(|| inject_message::Want::of(ast)).flatten();
    if event || abort || message.is_some() {
        (platform, signal) = inject_event::inject(ast, abort, message.as_ref());
        dom |= !platform.is_empty();
    }
    // an entry made from a Blob is a File, which the Blob injection
    // below brings; a FormData is no value `structuredClone` copies
    let mut form_class = None;
    if let Some((class, blobs)) = form.then(|| inject_form_data::inject(ast)).flatten() {
        platform.push(class);
        blob |= blobs;
        form_class = Some(class);
    }
    // a Request's body may be a Blob or a URLSearchParams, and it reads Headers
    let urls = (url || params).then(|| url::plan(ast, params, params_spelled));
    if let Some((class, blobs)) =
        (request.then(|| inject_request::inject(ast, signal, form_class, urls.as_ref()))).flatten()
    {
        platform.push(class);
        blob |= blobs;
        headers = true;
    }
    if streams || types.any() {
        platform.extend(inject_streams::inject(ast, signal, types));
    }
    if let Some(class) = pattern.then(|| inject_url_pattern::inject(ast)).flatten() {
        platform.push(class);
    }
    // a posted message is copied with the walk
    let walk = message.as_ref().is_some_and(inject_message::Want::ports);
    let sclone = walk || ((sclone || timing) && inject_structured_clone::read_free(ast));
    let copy = (blob.then(|| inject_blob::inject(ast, sclone)).flatten()).unwrap_or_default();
    // a value it cannot clone is a DataCloneError, an instance of an
    // injected platform class among them
    if sclone {
        if headers && headers::wanted(ast) {
            platform.push(headers::NAME);
        }
        if inject_structured_clone::inject(ast, program_exprs, &platform, &copy, walk) {
            dom = true;
        }
    }
    if dom {
        inject_dom_exception::inject(ast);
    }
    if let Some(plan) = urls {
        url::inject(ast, &plan);
    }
    if enc {
        text_codec::inject(ast, &ENCODER);
    }
    if dec {
        text_codec::inject(ast, &DECODER);
    }
    // an injected fetch answers Response objects, which keep a Headers
    let for_fetch = fetch && !native && inject_fetch::inject(ast, lean.as_ref(), direct, signal);
    ast.fetch_left_free = fetch && !for_fetch;
    if (response || for_fetch) && response::inject(ast, lean.as_ref(), for_fetch, signal) {
        headers = true;
    }
    if headers {
        headers::inject(ast, lean.as_ref());
    }
    if navigator {
        inject_navigator::inject(ast);
    }
}

/// Some `globalThis.<name>` member read is in the program, also through
/// any `as`, `!` or parentheses over `globalThis`.
pub(super) fn reads_through_global_object(ast: &Ast, name: &str) -> bool {
    (ast.exprs.iter()).any(|e| match e {
        Expr::Member { obj, name: n } => {
            n == name && matches!(ast.get_expr(strip_as(ast, *obj)), Expr::Ident(g) if g == GLOBAL)
        }
        _ => false,
    })
}

/// The expression `e` is, under any `as`, `!` or parentheses.
fn strip_as(ast: &Ast, mut e: super::ExprId) -> super::ExprId {
    while let Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    e
}

/// Some read of `name` resolves past every scope of the program.
pub(super) fn read_free(ast: &Ast, name: &str) -> bool {
    reads_through_global_object(ast, name)
        || (super::free_vars::free_vars_of_body(ast, &[], &ast.stmts).iter()).any(|n| n == name)
}

/// Some member read or string of the program is `name`.
pub(super) fn spells_name(ast: &Ast, name: &str) -> bool {
    ast.exprs.iter().any(|e| match e {
        Expr::Member { name: n, .. } | Expr::OptChain { name: n, .. } => n == name,
        Expr::String(s) => s == name,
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
    record_classes(ast, &injected);
    ast.stmts.splice(0..0, injected);
}

/// Records the classes an injected source declared.
fn record_classes(ast: &mut Ast, injected: &[Stmt]) {
    for s in injected {
        if let Stmt::ClassDecl { name, .. } = s {
            ast.injected_source_classes.insert(name.clone());
        }
    }
}

/// The kernel that defines a property on the global object.
const DECLARE: &str = "__torajs_global_fn_declare";

/// `src`, followed by the statement that defines `name` on the global
/// object when the program uses the global object as a value other
/// than as the object of a known built-in's member read, which the G1
/// desugar turns into the bare name. `globalThis.globalThis` is the
/// global object itself, so it is such a use.
pub(super) fn with_global_property(ast: &Ast, src: &str, name: &str) -> String {
    with_global_property_as(ast, src, name, name)
}

/// [`with_global_property`] for a class `src` declares as `class`.
pub(super) fn with_global_property_as(ast: &Ast, src: &str, name: &str, class: &str) -> String {
    if global_value_use(ast) {
        with_declared_property_as(src, name, class)
    } else {
        src.to_string()
    }
}

/// [`with_global_property_as`] for the injected class declared as
/// `class` for the global `name`, `own` when the program declares `name`
/// itself. A program's own declaration is no property of the global
/// object (§16.1.7, §16.2.1.6.4), which keeps the injected class, except
/// a script's top-level `var` or function, which is that property.
pub(super) fn with_global_binding(
    ast: &Ast,
    src: &str,
    name: &str,
    class: &str,
    own: bool,
) -> String {
    if own && script_owns_property(ast, name) {
        return src.to_string();
    }
    with_global_property_as(ast, src, name, class)
}

/// The program is a script whose top level declares `name` as a `var`
/// or a function, which makes it an own property of the global object.
/// Asked of the goal, not of strictness: a strict script is a script.
pub(super) fn script_owns_property(ast: &Ast, name: &str) -> bool {
    let watch = std::collections::HashSet::from([name.to_string()]);
    ast.sloppy_script_goal
        && super::globalthis_member_scope::script_global_props(ast, &watch).contains(name)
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
    record_classes(ast, &injected);
    ast.stmts.splice(0..0, injected);
}

mod abort_src;
mod blob_src;
mod compression_streams_src;
mod event_kinds_src;
mod event_src;
mod fetch_demand;
pub(crate) mod fetch_direct;
mod fetch_init;
mod fetch_native;
mod fetch_src;
mod form_data_src;
mod global_events;
mod global_reach;
mod headers;
mod headers_src;
mod hidden_names;
mod inject_base64;
mod inject_blob;
mod inject_crypto;
mod inject_dom_exception;
mod inject_event;
mod inject_fetch;
mod inject_form_data;
mod inject_message;
mod inject_navigator;
mod inject_performance;
mod inject_request;
mod inject_streams;
mod inject_structured_clone;
mod inject_url_pattern;
mod message_src;
mod performance_timing_src;
pub(in crate::ast) use inject_fetch::written as fetch_written;
mod request_body_src;
mod request_init_src;
mod request_src;
mod response;
mod response_src;
mod streams_ann;
mod streams_pipe_src;
mod streams_queue_src;
mod streams_readable_api_src;
mod streams_readable_src;
mod streams_transform_src;
mod streams_writable_api_src;
mod streams_writable_src;
mod structured_clone_src;
mod text_streams_src;
mod transform_kinds;
pub(crate) mod url;
mod url_hidden;
mod url_init;
mod url_pattern_canon_src;
mod url_pattern_class_src;
mod url_pattern_ctor_src;
mod url_pattern_parse_src;
mod url_pattern_tokens_src;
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
            let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
            let before = format!("{ast:?}");
            inject_web_globals(&mut ast, types);
            assert_eq!(format!("{ast:?}"), before, "{src}");
        }
    }

    /// The injected source declares `name` on the global object.
    fn declared(src: &str, name: &str) -> bool {
        let mut ast = parsed(src);
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        let before = ast.exprs.len();
        inject_web_globals(&mut ast, types);
        (ast.exprs[before..].iter()).any(|e| matches!(e, crate::ast::Expr::String(s) if *s == name))
            && (ast.exprs[before..].iter())
                .any(|e| matches!(e, crate::ast::Expr::Ident(n) if n == super::DECLARE))
    }

    #[test]
    fn the_global_objects_own_property_is_a_value_use() {
        let src = "const g: any = globalThis.globalThis;\nconsole.log(g, new TextEncoder());\n";
        assert!(declared(src, "TextEncoder"));
        let src = "console.log(globalThis.Math, new TextEncoder());\n";
        assert!(!declared(src, "TextEncoder"));
    }

    #[test]
    fn a_read_of_crypto_brings_both() {
        let mut ast = parsed("console.log(typeof crypto);\n");
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        inject_web_globals(&mut ast, types);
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
            let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
            inject_web_globals(&mut ast, types);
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
            let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
            inject_web_globals(&mut ast, types);
            assert!(crate::ast::toplevel_binds(&ast, "crypto"), "{src}");
            assert_eq!(
                crate::ast::toplevel_binds(&ast, "__CryptoKey"),
                want,
                "{src}"
            );
        }
    }

    #[test]
    fn hmac_comes_only_with_sign_or_verify() {
        for (src, want) in [
            (
                "crypto.subtle.importKey(\"raw\", new Uint8Array(16), \"AES-GCM\", false, [\"encrypt\"]);\n",
                false,
            ),
            (
                "crypto.subtle.importKey(\"raw\", new Uint8Array(16), \"HMAC\", false, [\"sign\"]);\n",
                true,
            ),
            (
                "const s = crypto.subtle;\nconsole.log(typeof s.importKey, typeof s.verify);\n",
                true,
            ),
            // sign without a key operation brings nothing
            (
                "console.log(typeof crypto.subtle.sign, Math.sign(1));\n",
                false,
            ),
        ] {
            let mut ast = parsed(src);
            let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
            inject_web_globals(&mut ast, types);
            assert_eq!(
                crate::ast::toplevel_binds(&ast, "__subtle_hmac"),
                want,
                "{src}"
            );
        }
    }

    /// The right-hand class names of every `instanceof` after injection.
    fn instanceof_classes(src: &str) -> Vec<String> {
        let mut ast = parsed(src);
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        inject_web_globals(&mut ast, types);
        let mut seen: Vec<String> = (ast.exprs.iter())
            .filter_map(|e| match e {
                crate::ast::Expr::InstanceOf { rhs, .. } => match ast.get_expr(*rhs) {
                    crate::ast::Expr::Ident(n) => Some(n.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        seen.sort();
        seen
    }

    /// The `instanceof` classes a program that also clones has beyond
    /// those of the program alone and of a program that only clones.
    fn clone_adds(program: &str) -> Vec<String> {
        const CLONE: &str = "console.log(structuredClone(1));\n";
        let mut with = instanceof_classes(&format!("{program}{CLONE}"));
        for n in instanceof_classes(program)
            .into_iter()
            .chain(instanceof_classes(CLONE))
        {
            let i = with.iter().position(|w| *w == n).expect("still tested");
            with.remove(i);
        }
        with
    }

    #[test]
    fn structured_clone_refuses_only_the_platform_classes_the_program_gets() {
        assert!(clone_adds("").is_empty());
        assert_eq!(clone_adds("new Headers();\n"), ["Headers"]);
        assert_eq!(clone_adds("new URLPattern();\n"), ["URLPattern"]);
        let abort = "new AbortController();\n";
        assert_eq!(
            clone_adds(abort),
            ["AbortController", "Event", "EventTarget"]
        );
        assert_eq!(clone_adds("new Event(\"x\");\n"), ["Event", "EventTarget"]);
        assert!(clone_adds("class Headers {}\nnew Headers();\n").is_empty());
        assert_eq!(
            clone_adds("class Event {}\nnew AbortController();\n"),
            ["AbortController", "EventTarget", "__Event"]
        );
    }
}
