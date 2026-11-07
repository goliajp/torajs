//! Where an imported module's spans point.
//!
//! §20.2.3.5 answers a function's (or class's) own source text, and the
//! text of one declared in an imported module is that module file's. Every
//! consumer of a recorded span slices one string, `Ast::fn_text`; a module
//! file's text is appended to `Ast::module_text` and its tokens are shifted
//! onto it before the parse, so each span the parse records (expressions,
//! declarations, class bodies, erased type annotations, the parser's own
//! side tables) indexes that string and lands past the entry's text.
//!
//! A built-in module's text is synthesized, and its functions are native
//! (`function existsSync() { [native code] }`): it is parsed on its own
//! and its spans are reset to the `(0, 0)` "no user source" sentinel.

use crate::ast::{Ast, Stmt};
use crate::lexer::{Span, Spanned, TemplatePart, Token};
use crate::parser::{self, Dialect};

/// One module text on its way through the parse.
pub(in crate::modules) struct Placed {
    /// `Ast::module_text`, taken out for the parse to borrow; for a
    /// built-in module, its own text
    text: String,
    is_file: bool,
    /// first byte of the module's text in `Ast::module_text`
    base: u32,
    type_at: usize,
    strict_at: usize,
}

impl Placed {
    /// Append `src` to the shared text when it is a file's, shifting
    /// `tokens` onto it.
    pub(in crate::modules) fn new(
        ast: &mut Ast,
        src: &str,
        tokens: &mut [Spanned],
        is_file: bool,
    ) -> Self {
        let (type_at, strict_at) = (ast.type_ann_spans.len(), ast.strict_code_spans.len());
        if !is_file {
            return Self {
                text: src.to_string(),
                is_file,
                base: 0,
                type_at,
                strict_at,
            };
        }
        let mut text = std::mem::take(&mut ast.module_text);
        if text.is_empty() {
            text.push_str(&ast.source);
        }
        // the separator keeps a module's first byte past the entry's end,
        // where no entry location is (`Ast::byte_to_line_col`)
        text.push('\n');
        let base = text.len() as u32;
        text.push_str(src);
        shift(tokens, base);
        Self {
            text,
            is_file,
            base,
            type_at,
            strict_at,
        }
    }

    pub(in crate::modules) fn parse(
        &self,
        ast: &mut Ast,
        tokens: &[Spanned],
        dialect: Dialect,
    ) -> Result<usize, String> {
        match self.is_file {
            true => parser::entry::parse_module_into(&self.text, tokens, ast, dialect, self.base),
            false => parser::parse_into_as(&self.text, tokens, ast, dialect),
        }
    }

    /// Hand the shared text back to `ast`, and settle the spans the parse
    /// recorded from `expr_at` on; answers `parsed`.
    pub(super) fn finish(
        self,
        ast: &mut Ast,
        expr_at: usize,
        parsed: Result<usize, String>,
    ) -> Result<usize, String> {
        self.finish_as(ast, expr_at, parsed, true)
    }

    /// [`Self::finish`] for a file of module code (`module_code`), or of
    /// CommonJS code, whose strictness is its own prologue's.
    pub(in crate::modules) fn finish_as(
        self,
        ast: &mut Ast,
        expr_at: usize,
        parsed: Result<usize, String>,
        module_code: bool,
    ) -> Result<usize, String> {
        if self.is_file {
            // module code is strict code, all of it and nothing before it
            // (§11.2.2); a top-level prologue's range reaches back to 0
            if module_code {
                ast.strict_code_spans.truncate(self.strict_at);
                (ast.strict_code_spans).push((self.base, self.text.len() as u32));
            }
            ast.module_text = self.text;
            return parsed;
        }
        let at = parsed?;
        for sp in &mut ast.expr_spans[expr_at..] {
            *sp = Span { start: 0, end: 0 };
        }
        ast.type_ann_spans.truncate(self.type_at);
        ast.stmts[at..].iter_mut().for_each(clear_spans);
        Ok(at)
    }
}

/// A built-in module's declarations sit under `export`.
fn clear_spans(s: &mut Stmt) {
    match s {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => clear_spans(inner),
        Stmt::Multi(v) => v.iter_mut().for_each(clear_spans),
        s => crate::modules::splice::clear_injected_spans(s),
    }
}

fn shift(tokens: &mut [Spanned], base: u32) {
    for t in tokens {
        t.span.start += base;
        t.span.end += base;
        if let Token::Template { parts } = &mut t.token {
            for p in parts {
                if let TemplatePart::Expr(inner) = p {
                    shift(inner, base);
                }
            }
        }
    }
}
