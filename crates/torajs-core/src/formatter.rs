//! T-05 (v0.3.0) — `tr fmt` deterministic source reformatter.
//!
//! Re-emits valid TypeScript from the parsed AST in tr's canonical
//! style:
//!   - 2-space indent
//!   - single quotes for string literals
//!   - no trailing semicolons
//!   - no config knobs (prettier-shape opinionated; no .prettierrc)
//!
//! ## Comment preservation
//!
//! The lexer drops `//` and `/* */` comments before they reach the
//! AST, so an AST-walking formatter can't see them. To prevent silent
//! comment loss, `format()` runs a comment-detection pre-pass over
//! the raw source; if any line or block comment is found outside a
//! string / regex literal, it returns `FormatError::CommentsPresent`
//! and the CLI exits non-zero with a "comment preservation lands in
//! v0.4 (#N)" message. No `--force` flag is provided — silent
//! comment stripping is the kind of footgun this project's
//! `feedback_no_tech_debt` rule explicitly bans.
//!
//! ## Coverage
//!
//! Covers every Stmt and Expr variant that the conformance / examples
//! corpus uses (LetDecl, FnDecl, ClassDecl, If/While/For/Switch,
//! Return/Throw/Try, all Expr shapes including ObjectLit / ArrayLit
//! / ArrowFn / Closure / Ternary / OptChain / Nullish / PostIncr).
//! Compiler-synthesized shapes (`Stmt::Multi`, `Stmt::ForOfSplitIter`
//! when it predates a desugar pass) are formatted back into their
//! source-level equivalents. Anything genuinely unsupported panics
//! with a `not yet supported: fmt(<variant>)` message — same shape
//! as ssa_lower's panic-hook contract.

mod ann_guard;
mod exit_check;
mod fmt_expr;
mod fmt_jsx;
mod fmt_module_decl;
mod fmt_stmt;
mod fmt_stmt_decls;
mod fmt_stmt_sigs;

use crate::ast::{Ast, Stmt};
use crate::lexer;
use crate::parser;

#[derive(Debug)]
pub enum FormatError {
    Lex(String),
    Parse(String),
    /// Source contains line or block comments. `format()` refuses to
    /// strip them; comment-aware reformatter is roadmap T-Nfollowup.
    CommentsPresent,
    /// A type annotation the formatter cannot yet write back as
    /// TypeScript; the file is refused rather than printed wrong.
    /// `line` / `col` locate the statement or function holding it.
    Unrenderable {
        line: u32,
        col: u32,
        what: String,
    },
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::Lex(e) => write!(f, "lex error: {e}"),
            FormatError::Parse(e) => write!(f, "parse error: {e}"),
            FormatError::CommentsPresent => write!(
                f,
                "tr fmt: source contains comments — comment-preserving \
                 reformat is a v0.4 follow-up; refusing to strip them \
                 silently. (Run `tr fmt --strip-comments` once that \
                 flag lands, or pre-strip with another tool.)"
            ),
            FormatError::Unrenderable { line, col, what } => write!(
                f,
                "tr fmt: {line}:{col}: cannot write the {what} back as \
                 TypeScript yet; the file is left unchanged"
            ),
        }
    }
}

impl std::error::Error for FormatError {}

/// The printer's output, with the source tokens and statement rows the
/// exit check reads.
struct Printed {
    out: String,
    tokens: Vec<lexer::Spanned>,
    rows: Vec<parser::StmtGap>,
}

fn print(source: &str) -> Result<Printed, FormatError> {
    if has_comments_in_code(source) {
        return Err(FormatError::CommentsPresent);
    }
    let tokens = lexer::tokenize(source).map_err(FormatError::Lex)?;
    let (ast, doc) = parser::parse_program_doc(source, &tokens, false, parser::Dialect::Ts)
        .map_err(FormatError::Parse)?;
    let mut f = Formatter::new(&ast, source);
    for (i, stmt) in ast.stmts.iter().enumerate() {
        // a statement the parser synthesized has no row; it keeps the
        // previous statement's position
        if let Some(g) = doc.stmt_gaps.iter().find(|g| g.stmt == i) {
            f.pos = g.start;
        }
        f.fmt_top_stmt(stmt);
    }
    if let Some(e) = f.refusal() {
        return Err(e);
    }
    Ok(Printed {
        out: f.into_output(),
        tokens,
        rows: doc.stmt_gaps,
    })
}

pub fn format(source: &str) -> Result<String, FormatError> {
    let Printed { out, tokens, rows } = print(source)?;
    exit_check::check(source, &tokens, &rows, &out).map_err(|pos| {
        let (line, col) = ann_guard::line_col(source, pos);
        FormatError::Unrenderable {
            line,
            col,
            what: "rewritten statement".to_string(),
        }
    })?;
    Ok(out)
}

/// Detect whether source contains TS comments (`//` line or `/* */`
/// block) outside of string / template / regex literals. Mirrors the
/// lexer's tokenization rules well enough to avoid false positives on
/// `"http://..."` / `` `${'/'}` `` / `/[/]/g`. Worst-case false
/// positive flags fmt-able sources as comment-bearing — that's the
/// safe direction.
fn has_comments_in_code(src: &str) -> bool {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    while i < n {
        let c = bytes[i];
        match c {
            b'"' | b'\'' => {
                // Plain string literal.
                let q = c;
                i += 1;
                while i < n && bytes[i] != q {
                    if bytes[i] == b'\\' && i + 1 < n {
                        i += 2;
                        continue;
                    }
                    i += 1;
                }
                i = (i + 1).min(n);
            }
            b'`' => {
                // Template literal. Skip until matching backtick;
                // handle `${ ... }` interpolations by skipping
                // balanced braces (which themselves can contain any
                // shape including comments — we play it safe by
                // counting braces).
                i += 1;
                let mut brace = 0i32;
                while i < n {
                    let b = bytes[i];
                    if b == b'\\' && i + 1 < n {
                        i += 2;
                        continue;
                    }
                    if brace == 0 && b == b'`' {
                        i += 1;
                        break;
                    }
                    if b == b'$' && i + 1 < n && bytes[i + 1] == b'{' {
                        brace += 1;
                        i += 2;
                        continue;
                    }
                    if brace > 0 && b == b'{' {
                        brace += 1;
                    } else if brace > 0 && b == b'}' {
                        brace -= 1;
                    }
                    i += 1;
                }
            }
            b'/' if i + 1 < n => {
                let next = bytes[i + 1];
                if next == b'/' || next == b'*' {
                    return true;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    false
}

struct Formatter<'a> {
    ast: &'a Ast,
    source: &'a str,
    out: String,
    indent: usize,
    /// source offset of the innermost function declaration or
    /// top-level statement being written
    pos: u32,
    /// the first annotation that cannot be written back: where, and
    /// what carries it
    refused: Option<(u32, String)>,
}

impl<'a> Formatter<'a> {
    fn new(ast: &'a Ast, source: &'a str) -> Self {
        Self {
            ast,
            source,
            out: String::with_capacity(1024),
            indent: 0,
            pos: 0,
            refused: None,
        }
    }

    fn into_output(self) -> String {
        self.out
    }

    fn write(&mut self, s: &str) {
        self.out.push_str(s);
    }

    fn write_indent(&mut self) {
        for _ in 0..self.indent {
            self.out.push_str("  ");
        }
    }

    fn newline(&mut self) {
        self.out.push('\n');
    }

    /// Is this one of the `"use strict"` directives the PARSER wrote,
    /// into a body that is strict only by lexical inheritance
    /// (`parser::strict_directive`)? Those must not be re-emitted.
    /// Printing one would put an explicit directive into a function
    /// that may have a non-simple parameter list — the §15.1.3
    /// SyntaxError — so `tr fmt` would be handing back source its own
    /// parser rejects. Nothing is lost: the source states the
    /// strictness once, in the enclosing function, and re-parsing this
    /// output derives every inherited copy again.
    pub(super) fn is_synth_strict_directive(&self, s: &Stmt) -> bool {
        matches!(s, Stmt::Expr(e) if self.ast.synth_strict_directives.contains(e))
    }

    fn fmt_top_stmt(&mut self, s: &Stmt) {
        self.fmt_stmt(s);
        self.newline();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(src: &str) -> String {
        format(src).expect("fmt")
    }

    #[test]
    fn simple_let() {
        let out = fmt("let x:i64=1\n");
        assert_eq!(out, "let x: i64 = 1\n");
    }

    #[test]
    fn fn_decl_and_call() {
        let src = "function add(a:i64,b:i64):i64{return a+b}\nadd(1,2)\n";
        let out = fmt(src);
        assert!(out.contains("function add(a: i64, b: i64): i64"));
        assert!(out.contains("return a + b"));
        assert!(out.contains("add(1, 2)"));
    }

    #[test]
    fn import_attributes_print_as_source() {
        let src = "import d from \"./a.json\" with { type: \"json\" };\n\
                   export {} from \"./a.json\" with { type: \"json\" };\n";
        let out = fmt(src);
        // the key's quotes are not kept, so a quoted key would change a token
        let quoted = "import d from \"./a.json\" with { \"type\": \"json\" };\n";
        assert!(format(quoted).is_err());
        assert!(
            out.contains("import d from './a.json' with { type: 'json' }"),
            "{out}"
        );
        assert!(
            out.contains("export {  } from \"./a.json\" with { type: 'json' }"),
            "{out}"
        );
        assert_eq!(fmt(&out), out, "fmt is not idempotent");
    }

    #[test]
    fn idempotent_round_trip() {
        let src = "let x:i64=1\nfunction id<T>(v:T):T{return v}\nid(x)\n";
        let one = fmt(src);
        let two = fmt(&one);
        assert_eq!(one, two, "fmt is not idempotent");
        // explicit type arguments are not written back yet
        assert!(
            format("let x: i64 = 1\nfunction id<T>(v: T): T {\n  return v\n}\nid<i64>(x)\n")
                .is_err()
        );
    }

    #[test]
    fn type_alias_prints_its_target() {
        let cases = [
            ("type ID = number;\n", "type ID = number\n"),
            ("type List<T> = T[];\n", "type List<T> = T[]\n"),
            ("type Box<T> = { v: T };\n", "type Box<T> = { v: T }\n"),
            (
                "type P = { x: number, y: string };\n",
                "type P = { x: number, y: string }\n",
            ),
        ];
        for (src, want) in cases {
            let out = fmt(src);
            assert_eq!(out, want, "{src}");
            assert_eq!(fmt(&out), out, "fmt is not idempotent: {src}");
        }
    }

    /// `src` is refused: the position and carrier the error names, with
    /// no parser marker in the message.
    fn refused(src: &str) -> (u32, String) {
        match format(src) {
            Err(e @ FormatError::Unrenderable { line, .. }) => {
                let msg = e.to_string();
                assert!(!msg.contains("__"), "{msg}");
                (line, msg)
            }
            other => panic!("{src}: expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn annotations_that_cannot_be_written_back_refuse_the_file() {
        let cases = [
            (
                "let a: i64 = 1\nlet x: number | string = 1\n",
                2,
                "variable `x`",
            ),
            (
                "function f(): string | null {\n  return null\n}\n",
                1,
                "`f`",
            ),
            (
                "let a: i64 = 1\ntype P = { y?: number }\n",
                2,
                "field `y` of `P`",
            ),
            ("type U = number | string\n", 1, "type alias `U`"),
            ("let d: { [k: string]: number } = {}\n", 1, "variable `d`"),
            ("class C {\n  f: () => void\n}\n", 1, "field `f` of `C`"),
            (
                "let a: i64 = 1\nfunction g(cb: (x: number) => void) {\n}\n",
                2,
                "parameter `cb`",
            ),
            (
                "let v: any = 1\nconst w = v as { a: number }\n",
                2,
                "an `as` expression",
            ),
        ];
        for (src, line, what) in cases {
            let (got, msg) = refused(src);
            assert_eq!(got, line, "{src}: {msg}");
            assert!(msg.contains(what), "{src}: {msg}");
        }
    }

    #[test]
    fn non_null_assertion_prints_as_postfix() {
        let cases = [
            ("let a: i64 = 1\nlet b = a!\n", "let b = a!\n"),
            ("let a: i64 = 1\nlet c = (a + a)!\n", "let c = (a + a)!\n"),
        ];
        for (src, want) in cases {
            let out = fmt(src);
            assert!(out.ends_with(want), "{src}: {out}");
            assert_eq!(fmt(&out), out, "fmt is not idempotent: {src}");
        }
    }

    #[test]
    fn an_operand_that_binds_looser_keeps_its_parentheses() {
        for src in [
            "let x: any = null\nx ?? (x = 1)\n",
            "let a: any = null\nlet b = (a ?? 1) + 1\nlet c = (a ? 1 : 2) * 2\n",
            "let a: any = null\nlet d = !(a ?? 1)\n",
        ] {
            assert_eq!(fmt(src), src);
        }
    }

    #[test]
    fn refuses_to_strip_comments() {
        let src = "// hello\nlet x: i64 = 1\n";
        assert!(matches!(format(src), Err(FormatError::CommentsPresent)));
    }

    #[test]
    fn block_comment_detected() {
        let src = "/* hello */\nlet x: i64 = 1\n";
        assert!(matches!(format(src), Err(FormatError::CommentsPresent)));
    }

    #[test]
    fn url_in_string_is_not_a_comment() {
        let src = "let url: string = 'https://example.com/path'\n";
        // Should NOT detect the `//` inside the string literal.
        let out = fmt(src);
        assert!(out.contains("https://example.com/path"));
    }

    #[test]
    fn single_quotes_emitted() {
        let src = "let s: string = \"hello\"\n";
        let out = fmt(src);
        assert!(out.contains("'hello'"));
    }
}
