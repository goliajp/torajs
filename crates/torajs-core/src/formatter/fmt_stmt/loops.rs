use crate::ast::{ExprId, Stmt};

use super::super::Formatter;

impl Formatter<'_> {
    /// `Stmt::For` arm body — classic three-slot `for (init; cond;
    /// step) body`, each slot optional.
    pub(super) fn fmt_for(
        &mut self,
        init: Option<&Stmt>,
        cond: Option<ExprId>,
        step: Option<ExprId>,
        body: &Stmt,
    ) {
        self.write_indent();
        self.write("for (");
        if let Some(i) = init {
            self.fmt_for_init(i);
        }
        self.write("; ");
        if let Some(c) = cond {
            self.fmt_expr(c);
        }
        self.write("; ");
        if let Some(st) = step {
            self.fmt_expr(st);
        }
        self.write(") ");
        self.fmt_braced_or_inline(body);
    }

    /// `Stmt::ForOfSplitIter` arm body — format back to source-level
    /// `for (let v of x.split(s)) body` since that's what the user
    /// wrote pre-parser-rewrite.
    pub(super) fn fmt_for_of_split_iter(
        &mut self,
        var_name: &str,
        parent: ExprId,
        sep: ExprId,
        body: &Stmt,
    ) {
        self.write_indent();
        self.write("for (let ");
        self.write(var_name);
        self.write(" of ");
        self.fmt_expr(parent);
        self.write(".split(");
        self.fmt_expr(sep);
        self.write(")) ");
        self.fmt_braced_or_inline(body);
    }
}
