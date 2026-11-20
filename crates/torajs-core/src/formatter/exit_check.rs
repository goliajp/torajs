//! The exit every formatted file leaves through.
//!
//! `tr fmt` may change whitespace, line breaks, string quotes,
//! semicolons, redundant parentheses and trailing commas, and nothing
//! else. Two checks hold it to that, and either one failing refuses
//! the whole file:
//!
//! - the token check: the output's tokens equal the source's, one by
//!   one, once `;`, `(`, `)` and `,` are dropped from both. Strings
//!   compare by value, numbers by spelling, and a template literal is
//!   opened up so the tokens of its substitutions join the sequence.
//!   A rewrite the parser leaves no trace of in the tree (`const`
//!   printed as `let`, `x += 1` as `x = x + 1`) is caught here;
//! - the tree check: the output parses to the same `Ast` as the
//!   source. This covers the tokens the first check drops: a lost
//!   parenthesis or a missing semicolon changes the tree. Every source
//!   offset the tree holds is first replaced by the ordinal of the
//!   token it points at, so moving text around compares equal while a
//!   table entry pointing at a different token does not. Only the
//!   source text itself, and what is computed from it, stays out.

use crate::ast::{Ast, Expr, StaticInit, Stmt};
use crate::ast_closure_param_tag_retag::push_child_stmts_mut;
use crate::lexer::{self, Span, Spanned, TemplatePart, Token};
use crate::parser::{self, StmtGap};

/// One token as the token check compares it.
#[derive(Debug, PartialEq)]
enum Tok<'t> {
    Token(&'t Token),
    Number(&'t str),
    TemplateOpen,
    TemplateLit(&'t TemplatePart),
    TemplateClose,
}

/// A text's tokens with `;` `(` `)` `,` dropped and templates opened.
#[derive(Default)]
struct Stream<'t> {
    toks: Vec<Tok<'t>>,
    /// source offset of each entry of `toks`
    at: Vec<u32>,
    /// the spans an offset is mapped through: every entry of `toks`
    /// but a template's literal parts, which have no span of their own
    spans: Vec<Span>,
}

impl<'t> Stream<'t> {
    fn new(text: &'t str, tokens: &'t [Spanned]) -> Self {
        let mut s = Stream::default();
        s.push(text, tokens);
        s
    }

    fn tok(&mut self, t: Tok<'t>, span: Option<Span>, at: u32) {
        self.toks.push(t);
        self.at.push(at);
        self.spans.extend(span);
    }

    fn push(&mut self, text: &'t str, tokens: &'t [Spanned]) {
        for t in tokens {
            let (lo, hi) = (t.span.start, t.span.end);
            match &t.token {
                Token::Semi | Token::LParen | Token::RParen | Token::Comma | Token::Eof => {}
                Token::Number(_) => self.tok(
                    Tok::Number(&text[lo as usize..hi as usize]),
                    Some(t.span),
                    lo,
                ),
                Token::Template { parts } => {
                    let open = Span {
                        start: lo,
                        end: lo + 1,
                    };
                    self.tok(Tok::TemplateOpen, Some(open), lo);
                    for p in parts {
                        match p {
                            TemplatePart::Lit { .. } => self.tok(Tok::TemplateLit(p), None, lo),
                            TemplatePart::Expr(inner) => self.push(text, inner),
                        }
                    }
                    let close = Span {
                        start: hi - 1,
                        end: hi,
                    };
                    self.tok(Tok::TemplateClose, Some(close), hi - 1);
                }
                tok => self.tok(Tok::Token(tok), Some(t.span), lo),
            }
        }
    }

    /// The ordinal of the token holding or following offset `p`.
    fn point(&self, p: u32) -> u32 {
        self.spans.partition_point(|s| s.end <= p) as u32
    }

    /// `lo..hi` as the ordinals of its first token and one past its
    /// last; the unset `(0, 0)` stays as it is.
    fn range(&self, lo: u32, hi: u32) -> (u32, u32) {
        if (lo, hi) == (0, 0) {
            return (0, 0);
        }
        let end = self.spans.partition_point(|s| s.start < hi) as u32;
        (self.point(lo), end)
    }

    fn span(&self, s: Span) -> Span {
        let (start, end) = self.range(s.start, s.end);
        Span { start, end }
    }
}

/// Check `out`, printed from `source`. `Err` holds the source offset of
/// the first top-level statement that differs.
pub(super) fn check(
    source: &str,
    tokens: &[Spanned],
    rows: &[StmtGap],
    out: &str,
) -> Result<(), u32> {
    let row_at = |p: u32| {
        let k = rows.partition_point(|r| r.start <= p);
        rows.get(k.saturating_sub(1)).map_or(0, |r| r.start)
    };
    let first = rows.first().map_or(0, |r| r.start);
    let Ok(out_tokens) = lexer::tokenize(out) else {
        return Err(first);
    };
    let src = Stream::new(source, tokens);
    let dst = Stream::new(out, &out_tokens);
    if let Some(i) =
        (0..src.toks.len().max(dst.toks.len())).find(|&i| src.toks.get(i) != dst.toks.get(i))
    {
        return Err(src.at.get(i).map_or(first, |&p| row_at(p)));
    }
    let (Ok(base), Ok(reread)) = (
        parser::parse_program(source, tokens, false, parser::Dialect::Ts),
        parser::parse_program(out, &out_tokens, false, parser::Dialect::Ts),
    ) else {
        return Err(first);
    };
    let a = normalized(base.clone(), &src);
    let b = normalized(reread, &dst);
    if a == b {
        return Ok(());
    }
    if let Some(i) =
        (0..a.stmts.len().max(b.stmts.len())).find(|&i| a.stmts.get(i) != b.stmts.get(i))
    {
        let k = rows.partition_point(|r| r.stmt <= i);
        return Err(rows.get(k.saturating_sub(1)).map_or(first, |r| r.start));
    }
    // the earliest source position among the expressions that differ;
    // a node the parser made carries no span of its own
    let at = (0..a.exprs.len().max(b.exprs.len()))
        .filter(|&i| a.exprs.get(i) != b.exprs.get(i) || a.expr_spans.get(i) != b.expr_spans.get(i))
        .filter_map(|i| base.expr_spans.get(i))
        .filter(|s| (s.start, s.end) != (0, 0))
        .map(|s| s.start)
        .min();
    Err(at.map_or(first, row_at))
}

/// `ast` with every source offset replaced by its token ordinal in `s`,
/// and the source text and what is computed from it cleared.
fn normalized(mut ast: Ast, s: &Stream<'_>) -> Ast {
    ast.source.clear();
    ast.module_text.clear();
    ast.newline_offsets.clear();
    for sp in ast.expr_spans.iter_mut().chain(&mut ast.type_ann_spans) {
        *sp = s.span(*sp);
    }
    for sp in ast
        .class_decl_spans
        .values_mut()
        .chain(ast.class_decl_spans_by_decl.values_mut())
    {
        *sp = s.span(*sp);
    }
    for (lo, hi) in &mut ast.strict_code_spans {
        (*lo, *hi) = s.range(*lo, *hi);
    }
    ast.ret_written = (ast.ret_written.into_iter())
        .map(|((lo, hi), w)| (s.range(lo, hi), w))
        .collect();
    ast.gen_param_destr_prefix_at = (ast.gen_param_destr_prefix_at.into_iter())
        .map(|((n, lo, hi), v)| {
            let (lo, hi) = s.range(lo, hi);
            ((n, lo, hi), v)
        })
        .collect();
    let points = (ast.strict_reserved_positions.iter_mut().map(|e| &mut e.0))
        .chain(ast.legacy_octal_positions.iter_mut().map(|e| &mut e.0))
        .chain(ast.annexb_fn_positions.iter_mut().map(|e| &mut e.0))
        .chain(ast.dup_param_positions.iter_mut().map(|e| &mut e.0))
        .chain(&mut ast.annexb_forin_init_positions)
        .chain(&mut ast.yield_ident_positions)
        .chain(&mut ast.await_ident_positions)
        .chain(&mut ast.module_await_positions)
        .chain(&mut ast.jsx_at);
    for p in points {
        *p = s.point(*p);
    }
    for d in &mut ast.dict_sites {
        d.key_at = s.point(d.key_at);
        d.key_src.clear();
        d.value_src.clear();
        for (_, _, src, at) in &mut d.members {
            src.clear();
            *at = s.point(*at);
        }
    }
    map_stmt_spans(&mut ast.stmts, s);
    for e in &mut ast.exprs {
        if let Expr::ArrowFn { body, .. } = e {
            map_stmt_spans(body, s);
        }
    }
    ast
}

/// Map the span every function declaration and class method in
/// `stmts` carries, at any depth.
fn map_stmt_spans(stmts: &mut [Stmt], s: &Stream<'_>) {
    let mut stack: Vec<&mut Stmt> = stmts.iter_mut().collect();
    while let Some(st) = stack.pop() {
        match st {
            Stmt::FnDecl { span, body, .. } => {
                *span = s.span(*span);
                stack.extend(body.iter_mut());
            }
            Stmt::ClassDecl {
                ctor,
                methods,
                static_methods,
                static_init,
                ..
            } => {
                for m in methods.iter_mut().chain(static_methods.iter_mut()) {
                    m.span = s.span(m.span);
                    stack.extend(m.body.iter_mut());
                }
                if let Some(c) = ctor {
                    stack.extend(c.body.iter_mut());
                }
                for i in static_init {
                    if let StaticInit::Block(b) = i {
                        stack.extend(b.iter_mut());
                    }
                }
            }
            other => push_child_stmts_mut(other, &mut stack),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FormatError, format};

    /// The line `format` refuses `src` at; the message spells no
    /// internal name.
    fn refused_at(src: &str) -> u32 {
        match format(src) {
            Err(e @ FormatError::Unrenderable { line, .. }) => {
                let msg = e.to_string();
                assert!(!msg.contains("__"), "{msg}");
                assert!(msg.contains("rewritten statement"), "{msg}");
                line
            }
            other => panic!("{src}: expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_rewrite_the_parser_made_refuses_the_file() {
        let cases = [
            // private name
            (
                "class C {\n  #x = 1\n  get() {\n    return this.#x\n  }\n}\n",
                1,
            ),
            // for-of source temporary
            (
                "const m: any = new Map()\nfor (const v of m.values()) {\n  console.log(v)\n}\n",
                2,
            ),
            // object rest
            ("const o = { a: 1, b: 2 }\nconst { a, ...rest } = o\n", 2),
            // class expression
            ("const K = class {\n  m() {\n    return 1\n  }\n}\n", 1),
            // `in` lowered to a helper call
            ("var arr = [1, 2, 3]\nconsole.log('1' in arr)\n", 2),
            // templates, with and without substitutions
            ("let i = 1\nconsole.log(`a${i}`)\n", 2),
            (
                "let i = 1\nlet String = (v: number) => 0\nlet t = `a${i}`\n",
                3,
            ),
            ("let i = 1\nlet String = 0\nlet t = `a${`b${i}`}`\n", 3),
            ("let a = 1\nlet s = `abc`\n", 2),
            // async functions and `await`
            ("let a = 1\nasync function f() {\n  return 1\n}\n", 2),
            ("let a = 1\nconst f = async () => 1\n", 2),
            (
                "async function g() {\n  return 1\n}\nasync function h() {\n  const value = await g()\n  return value\n}\n",
                1,
            ),
            // method shorthand and function expressions printed as arrows
            ("const o: any = { v: 1, m() { return this.v } }\n", 1),
            (
                "let a = 1\nconst o = { v: 1, f: function () { return this.v } }\n",
                2,
            ),
            // a member read on a looser operand
            ("let a = 1\nlet b = 2\nconsole.log((a + b).toString())\n", 3),
            // two statements read as one call
            ("let a: any = 1\nlet b = 2\na;\n(0, console.log)('x')\n", 3),
            // a number keeps its spelling
            ("let a = 1\nlet b = 0x10\n", 2),
            // property shorthand
            ("let x = 1\nlet o = { x: x }\n", 2),
        ];
        for (src, line) in cases {
            assert_eq!(refused_at(src), line, "{src}");
        }
    }

    #[test]
    fn compound_and_logical_assignment_refuse_the_file() {
        let pre = "let a = [[1]]\nlet o = { p: { q: 1 } }\nlet i = 0\nlet x: any = 1\n\
                   function f() {\n  return 0\n}\nfunction g() {\n  return o\n}\n";
        let line = pre.lines().count() as u32 + 1;
        for stmt in [
            "a[f()] += 1",
            "o.p.q += 1",
            "g().p += 1",
            "a[i++] -= 2",
            "a[f()][0] **= 2",
            "a[f()] |= 1",
            "a[f()] >>>= 1",
            "a[f()] &&= 0",
            "a[f()] ||= 1",
            "g().p ??= 1",
            "x += 1",
            "x ??= 1",
        ] {
            let src = format!("{pre}{stmt}\n");
            assert_eq!(refused_at(&src), line, "{stmt}");
        }
    }

    #[test]
    fn a_program_written_back_as_it_is_passes() {
        for src in [
            "let __x = 1\nconsole.log(__x, '__y')\n",
            "let a__b = 1\nlet $__c = a__b\n",
            "let x = 1\nx = x + 1\n",
            "let o = { p: 1 }\no.p = o.p + 1\n",
            "let a = [1, 2]\nlet k = 1\na[k] = a[k] ** 2\na[0] = a[0] << 1\n",
            "let a = [1, 2]\nfunction f() {\n  return 0\n}\na[f()]++\n--a[f()]\n",
            "let async = 1\nconsole.log(async)\n",
            "let o = { async: 1 }\nconsole.log(o.async)\n",
            "let x: any = null\nx = x ?? 1\nconsole.log(x)\n",
        ] {
            assert_eq!(format(src).expect("fmt"), src);
        }
    }

    #[test]
    fn spacing_semicolons_and_quotes_may_change() {
        let src = "let a=1;\nlet s=\"q\";\nconsole.log((a), s,);\n";
        assert_eq!(
            format(src).expect("fmt"),
            "let a = 1\nlet s = 'q'\nconsole.log(a, s)\n"
        );
    }
}
