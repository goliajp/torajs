//! Where one statement meets the next: bodies written without braces,
//! the keyword after a body, and the boundary in front of an
//! expression statement.

use crate::ast::Stmt;

use super::super::Formatter;

impl Formatter<'_> {
    /// A loop or `if` body: a block on the same line, anything else
    /// continuing the line without braces, as written.
    pub(super) fn fmt_body(&mut self, s: &Stmt) {
        match s {
            Stmt::Block(stmts) => self.fmt_block_braces(stmts),
            // several statements in one body position are one source
            // statement the parser split
            Stmt::Multi(v) if v.len() != 1 => self.refuse("rewritten statement"),
            _ => {
                self.inline_next = true;
                self.fmt_stmt(s);
                self.inline_next = false;
            }
        }
    }

    /// The keyword that follows a body (`else`, `while`): on the same
    /// line after a block, on the next line otherwise, where the line
    /// break ends the body's statement.
    pub(super) fn fmt_after_body(&mut self, body: &Stmt, kw: &str) {
        if matches!(body, Stmt::Block(_)) {
            self.write(" ");
        } else {
            self.newline();
            self.write_indent();
        }
        self.write(kw);
    }

    /// An expression statement may not start with `{`, `function` or
    /// `class`, which would read as another statement, and one starting
    /// with `(` `[` `` ` `` `+` `-` `/` would continue a previous
    /// statement that ends in an expression; that statement gets its
    /// `;` (one in front of this statement would be an empty statement
    /// of its own). `start` is where this statement begins in the
    /// output, `prev` where the previous one ends when it ends in an
    /// expression.
    pub(super) fn guard_statement_start(&mut self, start: usize, prev: Option<usize>) {
        let text = &self.out[start..];
        let keyword = |k: &str| {
            text.strip_prefix(k).is_some_and(|r| {
                !r.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$')
            })
        };
        if text.starts_with('{')
            || keyword("function")
            || keyword("class")
            || text.starts_with("let [")
        {
            self.out.insert(start, '(');
            self.write(")");
        } else if text.starts_with(['(', '[', '`', '+', '-', '/'])
            // a line break before `++` / `--` already ends the statement
            && !text.starts_with("++")
            && !text.starts_with("--")
            && let Some(p) = prev
            && p <= start
            && self.out[p..start].trim().is_empty()
        {
            self.out.insert(p, ';');
        }
    }
}

/// Does `s`, as printed, end in an expression that a following line
/// could continue?
pub(super) fn ends_with_expr(s: &Stmt) -> bool {
    match s {
        Stmt::Expr(_)
        | Stmt::LetDecl { .. }
        | Stmt::Return(Some(_))
        | Stmt::Throw(_)
        | Stmt::Yield(_)
        | Stmt::YieldInto { .. } => true,
        Stmt::ExportDecl { default_expr, .. } => default_expr.is_some(),
        Stmt::If {
            else_branch: Some(e),
            ..
        } => ends_with_expr(e),
        Stmt::If { then_branch, .. } => ends_with_expr(then_branch),
        Stmt::While { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForOf { body, .. }
        | Stmt::ForOfSplitIter { body, .. }
        | Stmt::Labeled { body, .. } => ends_with_expr(body),
        Stmt::Multi(v) => v.last().is_some_and(ends_with_expr),
        _ => false,
    }
}

/// Does `s` end in an `if` without `else`, through the bodies of loops
/// and labels written without braces?
pub(super) fn ends_open(s: &Stmt) -> bool {
    match s {
        Stmt::If {
            else_branch: None, ..
        } => true,
        Stmt::If {
            else_branch: Some(e),
            ..
        } => ends_open(e),
        Stmt::While { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForOf { body, .. }
        | Stmt::ForOfSplitIter { body, .. }
        | Stmt::Labeled { body, .. } => ends_open(body),
        _ => false,
    }
}
