//! The global object's side of a WinterTC name the program gets as
//! injected TypeScript (`crypto`, `DOMException`, `URL`): the
//! injection is a top-level binding, not a property of the global
//! object.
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

const GLOBAL: &str = "globalThis";

/// Injects `crypto`, `DOMException` and `URL` for a program that
/// reads them. Runs on every build, so the entry is one arena scan that
/// allocates nothing; a program that spells none of the names goes no
/// further.
pub fn inject_web_globals(ast: &mut Ast) {
    let (mut crypto, mut dom, mut url) = (false, false, false);
    for e in &ast.exprs {
        match e {
            Expr::Ident(n) | Expr::Member { name: n, .. } if n == inject_crypto::NAME => {
                crypto = true
            }
            Expr::Ident(n) | Expr::Member { name: n, .. } | Expr::New { class_name: n, .. }
                if n == inject_dom_exception::NAME || n == inject_dom_exception::FACTORY =>
            {
                dom = true
            }
            Expr::Ident(n) | Expr::Member { name: n, .. } | Expr::New { class_name: n, .. }
                if n == url::NAME =>
            {
                url = true
            }
            _ => {}
        }
    }
    // the injected crypto object calls the DOMException factory
    if crypto && inject_crypto::inject(ast) {
        dom = true;
    }
    if dom {
        inject_dom_exception::inject(ast);
    }
    if url {
        url::inject(ast);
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

/// The kernel that defines a property on the global object.
const DECLARE: &str = "__torajs_global_fn_declare";

/// `src`, followed by the statement that defines `name` on the global
/// object when the program uses the global object as a value other
/// than as the object of a known built-in's member read, which the G1
/// desugar turns into the bare name.
pub(super) fn with_global_property(ast: &Ast, src: &str, name: &str) -> String {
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
        format!("{src}{DECLARE}(\"{name}\", {name});\n")
    } else {
        src.to_string()
    }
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

mod inject_crypto;
mod inject_dom_exception;
pub(crate) mod url;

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
}
