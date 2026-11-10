//! What a documentation reader needs from a parse that the AST does
//! not keep: where each top-level statement sits in the text (the
//! lexer drops comments, so a `/** … */` is found again in the gap
//! before a statement). Only
//! [`parse_program_doc`](super::parse_program_doc) fills this; every
//! other parse leaves the parser's slot empty.

/// One top-level statement's place in the source text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StmtGap {
    /// index of the statement in `Ast::stmts`
    pub stmt: usize,
    /// end of the token before the statement (0 for the first one):
    /// the comments written above the statement lie in
    /// `gap_start..start`
    pub gap_start: u32,
    /// start of the statement's first token
    pub start: u32,
    /// end of the statement's last token
    pub end: u32,
}

#[derive(Debug, Clone, Default)]
pub struct DocTables {
    /// one row per top-level statement the program wrote, in order;
    /// statements the parser synthesizes in front of one get none
    pub stmt_gaps: Vec<StmtGap>,
}
