//! What a nested parse (a lib, eval or builtin-injection source, or an
//! imported module, appended to a non-empty arena) must leave as it
//! found it in the arena it appends to.

use std::collections::HashMap;

use crate::ast::Ast;
use crate::lexer::Span;

pub(super) struct Kept {
    spans: HashMap<String, Span>,
    spans_by_decl: HashMap<u32, Span>,
    prologue: bool,
}

impl Kept {
    /// The state of `target` a parse appending at `stmt_offset` /
    /// `id_offset` restores on exit; `None` for a whole-program parse,
    /// which starts from an empty arena.
    ///
    /// 420-06 — a nested parse records class spans that index ITS
    /// source text, not `ast.source`; slicing the main text with them
    /// is garbage or out of bounds (the disposable-stack inject panicked
    /// erase_types). The WHOLE table is snapshotted and restored: a
    /// key-only snapshot dropped the nested parse's new entries but let
    /// a same-named nested class OVERWRITE the main file's row in place
    /// (knife D — `class S1` in both entry and lib), handing the entry's
    /// toString slice a span into the lib's text. A whole-program parse
    /// keeps its spans.
    ///
    /// Same nested-parse story for the program-level `"use strict"`
    /// verdict: an imported module is its own program and an eval text
    /// is its own Script, so neither may answer the question "did the
    /// ENTRY say it" (the field's doc).
    pub(super) fn take(target: &Ast, stmt_offset: usize, id_offset: u32) -> Option<Kept> {
        (stmt_offset > 0 || id_offset > 0).then(|| Kept {
            spans: target.class_decl_spans.clone(),
            spans_by_decl: target.class_decl_spans_by_decl.clone(),
            prologue: target.program_strict_prologue,
        })
    }

    /// Puts the kept state back; a module file placed in
    /// [`Ast::module_text`] (`text_at` nonzero) keeps its by-declaration
    /// spans, which index that text.
    pub(super) fn restore(self, target: &mut Ast, text_at: u32) {
        target.class_decl_spans = self.spans;
        if text_at == 0 {
            target.class_decl_spans_by_decl = self.spans_by_decl;
        }
        target.program_strict_prologue = self.prologue;
    }
}
