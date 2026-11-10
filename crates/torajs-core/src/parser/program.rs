//! The top-level program loop — the one statement stream that is not
//! a function body, and therefore the one whose directive prologue
//! answers §11.2.2's question about GLOBAL code rather than function
//! code.

use super::*;

impl Parser<'_> {
    pub(super) fn parse_program(&mut self) -> Result<(), String> {
        // §11.2.2 — global code is strict mode code when it opens with
        // a Use Strict Directive, and everything nested inherits that.
        // Tracked here rather than read back off `ast.stmts` for the
        // reason `arm_strict_directive_program` gives.
        let mut in_prologue = true;
        while !matches!(self.peek(), Token::Eof) {
            let first = self.pos;
            let stmt = self.parse_stmt()?;
            self.arm_strict_directive_program(&stmt, &mut in_prologue);
            // P8.5 — flush parser-synthesized class expressions
            // (`__ClassExpr_<id>` ClassDecls produced by class-in-
            // expression-position) immediately before the stmt that
            // owns their use site. Preserves: (i) parent-before-child
            // for `class extends Parent` (Parent was pushed in an
            // earlier iteration); (ii) synth-before-use (Ident hop in
            // the about-to-be-pushed stmt). Append-only — does not
            // alter the `stmt_offset` contract that `parse_into` relies
            // on for module merging.
            if !self.synth_classes.is_empty() {
                let synth: Vec<Stmt> = std::mem::take(&mut self.synth_classes);
                self.ast.stmts.extend(synth);
            }
            self.ast.stmts.push(stmt);
            if self.doc.is_some() {
                self.record_stmt_gap(first);
            }
        }
        Ok(())
    }

    /// The [`StmtGap`] of the statement just pushed, whose first token
    /// is `tokens[first]`.
    fn record_stmt_gap(&mut self, first: usize) {
        let tokens = self.tokens;
        let gap = StmtGap {
            stmt: self.ast.stmts.len() - 1,
            gap_start: first.checked_sub(1).map_or(0, |i| tokens[i].span.end),
            start: tokens[first].span.start,
            end: tokens[self.pos - 1].span.end,
        };
        if let Some(doc) = self.doc.as_deref_mut() {
            doc.stmt_gaps.push(gap);
        }
    }
}
