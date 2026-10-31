//! L-3 hover: the inferred type of the expression under the cursor.

use lsp_types::{Hover, HoverContents, MarkupContent, MarkupKind, Position, Range, Uri};

use super::dialect_of_uri;
use super::text_intel::{byte_to_position, position_to_byte, smallest_containing_expr};

/// L-3 — hover handler. Re-runs the typecheck pipeline (cached
/// types not yet implemented; that's L-6 perf), translates the
/// LSP (line, char) position to a byte offset, finds the smallest
/// Expr whose source span contains that offset, and looks up its
/// inferred type from the side table that `collect_types_and_errors`
/// populates as it walks. Returns None when the position doesn't
/// land on any typed Expr.
pub(super) fn compute_hover(uri: &Uri, text: &str, pos: Position) -> Option<Hover> {
    let computation = std::panic::AssertUnwindSafe(|| {
        let dialect = dialect_of_uri(uri);
        let tokens = torajs_core::lexer::tokenize_as(text, false, dialect).ok()?;
        let mut ast = torajs_core::parser::parse_program(text, &tokens, false, dialect).ok()?;
        ast.source = text.to_string();
        ast.warm_newline_cache();
        // No cross-file resolution + no desugars on the hover path;
        // they could mutate spans in ways that confuse the (line, col)
        // → ExprId lookup. The base parsed AST has the spans the user
        // sees in the editor.
        let (expr_types, _errs) = torajs_core::check::collect_types_and_errors(&ast);

        // Convert (line, char) to byte offset. LSP positions are
        // 0-indexed, UTF-16 code units; we treat them as UTF-8
        // byte offsets (good enough for ASCII; multibyte support
        // is a follow-up).
        let byte = position_to_byte(text, pos)?;
        let eid = smallest_containing_expr(&ast, byte)?;
        let ty = expr_types.get(&eid)?;
        let formatted = torajs_core::check::type_to_ann(ty);
        let span = ast.expr_spans.get(eid.0 as usize)?;
        let start_pos = byte_to_position(text, span.start);
        let end_pos = byte_to_position(text, span.end);
        Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: format!("```typescript\n{formatted}\n```"),
            }),
            range: Some(Range {
                start: start_pos,
                end: end_pos,
            }),
        })
    });
    std::panic::catch_unwind(computation).ok().flatten()
}
