//! The shadow answers, one `fnrepr new` line per function-typed slot:
//! kind, function, name or index, initializer, answer, what reached the
//! class, source offset and the text written there.

use super::flow::Solved;
use super::graph::Slot;
use crate::ast::Ast;
use crate::lexer::Span;

pub(super) fn print(ast: &Ast, mut solved: Solved) {
    let mut counts = [0usize; 3];
    let keys: Vec<(u32, Slot)> = (solved.g.keys.iter().enumerate())
        .filter_map(|(i, k)| k.clone().map(|k| (i as u32, k)))
        .collect();
    for (id, slot) in keys {
        let facts = solved.g.facts(id).clone();
        if !facts.fnish {
            continue;
        }
        let answer = facts.answer();
        counts[match answer {
            'F' => 0,
            'C' => 1,
            _ => 2,
        }] += 1;
        let mut why: Vec<&str> = facts.sinks.iter().copied().collect();
        if facts.cell {
            why.push("cell");
        }
        if facts.unknown {
            why.push("unknown");
        }
        let (kind, f, which, at, span) = describe(&solved, &slot, ast);
        let why = if why.is_empty() {
            "-".to_string()
        } else {
            why.join(",")
        };
        super::emit(&[
            "new",
            kind,
            if f.is_empty() { "-" } else { f },
            &which,
            &at,
            &answer.to_string(),
            &why,
            &span.start.to_string(),
            &text(ast, span),
        ]);
    }
    let [f, c, u] = counts;
    let line = format!("F={f} C={c} U={u} shared-init={}", solved.shared_inits);
    super::emit(&["summary", &line]);
}

/// Kind, function, name or index, initializer or element read, and the
/// span whose text stands for the slot.
fn describe<'s>(
    solved: &Solved,
    slot: &'s Slot,
    ast: &Ast,
) -> (&'static str, &'s str, String, String, Span) {
    let decl_span = |f: &str| {
        solved
            .decls
            .get(f)
            .map_or(Span { start: 0, end: 0 }, |d| d.span)
    };
    // an initializer the parser gave no span stands in by its function's
    let expr_span = |f: &str, e: crate::ast::ExprId| match ast.expr_spans.get(e.0 as usize) {
        Some(s) if s.end > s.start => *s,
        _ => decl_span(f),
    };
    match slot {
        Slot::Let { f, name, init } => {
            let at = init.0.to_string();
            ("let", f, name.clone(), at, expr_span(f, *init))
        }
        Slot::Bind { f, name, at } => {
            let span = expr_span(f, *at);
            ("bind", f, name.clone(), at.0.to_string(), span)
        }
        Slot::Param { f, i } => ("param", f, i.to_string(), "-".into(), decl_span(f)),
        Slot::Ret { f } => ("ret", f, "-".into(), "-".into(), decl_span(f)),
    }
}

/// The first 100 bytes of the source text `span` covers, on one line.
fn text(ast: &Ast, span: Span) -> String {
    let src = if ast.module_text.is_empty() {
        &ast.source
    } else {
        &ast.module_text
    };
    let (s, e) = (
        span.start as usize,
        (span.end as usize).min(span.start as usize + 100),
    );
    let mut end = e.min(src.len());
    while end > s && !src.is_char_boundary(end) {
        end -= 1;
    }
    match src.get(s..end) {
        Some(t) if !t.trim().is_empty() => t.to_string(),
        _ => "-".to_string(),
    }
}
