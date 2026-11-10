//! §16.2 ModuleItemList — the two productions a Statement cannot reach.
//!
//! `ImportDeclaration` and `ExportDeclaration` are ModuleItems, not
//! Statements. The grammar produces them from `ModuleItemList` and
//! from nowhere else, so a statement body — which is a StatementList
//! position — cannot hold one at all:
//!
//! ```text
//! if (false) export default null;              // SyntaxError
//! for (const x = 0; false;) import v from "m"; // SyntaxError
//! { import v from "m"; }                       // SyntaxError
//! ```
//!
//! These are early errors of the parse phase, not of evaluation: the
//! bodies above never run, and test262's `negative: phase: parse`
//! says so by refusing the program before `$DONOTEVALUATE()` matters.
//!
//! **The range this needs is already in a stream.** "Am I at the
//! module's top level" is answered by `stmt_depth`, which
//! `parse_stmt` increments on the way in: a statement `parse_program`
//! asked for sits at depth 1, and everything nested is deeper.
//! Threading a fresh `at_module_top` flag through the twenty-odd
//! nested `parse_stmt` call sites would be twenty-odd chances to
//! forget one.
//!
//! What this gate does NOT answer is the goal question — whether the
//! source is a Module at all. `eval("import v from 'm'")` is a Script
//! and so also a SyntaxError, but by §11.2 rather than by position,
//! and the sub-parser it runs under starts its own `stmt_depth`.
//! Different question, different judge; registered, not folded in.

use super::*;

impl Parser<'_> {
    /// Routes `import` / `export` in statement position, or refuses
    /// them where the position is not a ModuleItem one.
    ///
    /// `None` means the cursor holds neither — including the
    /// `import(...)` / `import.defer(...)` / `import.source(...)`
    /// EXPRESSION forms, which are ImportCalls (§13.3.10 plus the
    /// phase-import proposals) and legal in any statement position, and
    /// `import.meta` (§13.3.12). Those fall through to the
    /// expression-statement tail, whose primary tier owns them.
    pub(super) fn try_parse_module_item(&mut self) -> Option<Result<Stmt, String>> {
        let kw = if matches!(self.peek(), Token::Import)
            && !matches!(self.tokens[self.pos + 1].token, Token::LParen)
            && !(matches!(self.tokens[self.pos + 1].token, Token::Dot)
                && matches!(&self.tokens[self.pos + 2].token,
                    Token::Ident(n) if n == "defer" || n == "source" || n == "meta"))
        {
            "import"
        } else if matches!(self.peek(), Token::Export) {
            "export"
        } else {
            return None;
        };
        if self.stmt_depth != 1 {
            return Some(Err(format!(
                "an `{kw}` declaration may only appear at the top level of a module"
            )));
        }
        Some(if kw == "import" {
            self.parse_import()
        } else {
            self.parse_export()
        })
    }

    /// Whether the cursor sits at `import.meta`. A terminal is spelled
    /// as written (§5.1.5), so a `meta` written with an escape is not
    /// it: its token spans more than the four bytes of the word.
    pub(super) fn at_import_meta(&self) -> bool {
        matches!(self.peek(), Token::Import)
            && matches!(self.tokens[self.pos + 1].token, Token::Dot)
            && matches!(&self.tokens[self.pos + 2],
                meta if matches!(&meta.token, Token::Ident(n) if n == "meta")
                    && meta.span.end - meta.span.start == 4)
    }

    /// Whether the call `lhs` heading a for-in / for-of is the Annex B
    /// web-compat target (§13.15.1: AssignmentTargetType web-compat),
    /// which throws a ReferenceError when the loop writes it: only in
    /// sloppy code, never in an optional chain, and never `import.meta`,
    /// whose AssignmentTargetType is invalid wherever it is.
    pub(super) fn web_compat_call_target(&self, lhs: ExprId) -> bool {
        let import_meta = matches!(self.ast.get_expr(lhs), Expr::Call { callee, .. }
            if matches!(self.ast.get_expr(*callee),
                Expr::Ident(n) if n == crate::modules::import_meta::IMPORT_META));
        !self.strict_here() && !self.in_optional_chain(lhs) && !import_meta
    }

    /// §13.3.12 ImportMeta. `import.meta` reads as a call of the
    /// module's own accessor, which the module resolver names and
    /// defines per module (`modules::import_meta`); a call is not an
    /// assignment target, and ImportMeta's AssignmentTargetType is
    /// invalid. It is an early SyntaxError unless the goal is Module.
    pub(super) fn parse_import_meta(&mut self) -> Result<ExprId, String> {
        if self.script_goal {
            return Err(format!(
                "SyntaxError: `import.meta` is only valid in module code at {}",
                self.at()
            ));
        }
        self.pos += 3;
        self.ast.import_meta_present = true;
        let callee = (self.ast).add_expr(Expr::Ident(
            crate::modules::import_meta::IMPORT_META.to_string(),
        ));
        Ok(self.ast.add_expr(Expr::Call {
            callee,
            args: Vec::new(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use crate::lexer::tokenize;
    use crate::parser::{Dialect, parse_program};

    fn parse(src: &str, script_goal: bool) -> Result<crate::ast::Ast, String> {
        let tokens = tokenize(src).expect("tokenize");
        parse_program(src, &tokens, script_goal, Dialect::Ts)
    }

    #[test]
    fn import_meta_is_an_expression_of_module_code() {
        let ast = parse("import.meta.url;\nconst m = new import.meta();\n", false).unwrap();
        assert!(ast.import_meta_present);
        let e = parse("import.meta;\n", true).unwrap_err();
        assert!(e.contains("only valid in module code"), "{e}");
    }

    #[test]
    fn import_meta_is_not_an_assignment_target() {
        for src in [
            "import.meta = 1;",
            "import.meta++;",
            "[import.meta] = [1];",
            "for (import.meta in null);",
            "for (import.meta of []);",
            "import.m\\u0065ta;",
        ] {
            parse(src, false).unwrap_err();
        }
    }
}
