//! JSX in a `.tsx` / `.jsx` file: whether a `<` opens an element, and
//! the element's own tokens — tag and attribute names, attribute
//! strings, child text, the closing `</`. The lexer keeps a stack of
//! where it is inside elements; a `{}` container hands control back to
//! the main loop, which cuts ordinary tokens until the matching `}` and
//! then resumes here.
//!
//! Attribute strings and child text are kept as written: HTML
//! character references are not decoded at this layer.

use super::scan_ident::ident_start_at;
use super::util::{BraceKind, emit, is_ident_cont, line_terminator_at, regex_context};
use super::{Spanned, Token};

/// Where the lexer is inside JSX; one entry per open element, plus one
/// per open `{}` container.
#[derive(Clone, Copy, PartialEq, Eq)]
enum JsxCtx {
    /// between `<` and `>`: the element name and its attributes
    Tag,
    /// between the opening tag's `>` and the closing `</`
    Children,
    /// between `</` and `>`
    CloseTag,
    /// inside a `{}` container, where the main loop cuts tokens
    Expr,
}

/// The lexer's JSX state: the context stack, and the token count right
/// after the last element closed (a `/` or `<` there follows an
/// expression).
pub(super) struct Jsx {
    stack: Vec<JsxCtx>,
    end: usize,
}

impl Jsx {
    pub(super) fn new() -> Jsx {
        Jsx {
            stack: Vec::new(),
            end: usize::MAX,
        }
    }

    /// Whether the next token directly follows a JSX element.
    pub(super) fn follows(&self, out: &[Spanned]) -> bool {
        self.end == out.len()
    }

    pub(super) fn opens(
        &self,
        bytes: &[u8],
        i: u32,
        out: &[Spanned],
        rbrace_closed_block: bool,
    ) -> bool {
        !self.follows(out)
            && !generator_head(out)
            && opens_element(bytes, i, out.last().map(|s| &s.token), rbrace_closed_block)
    }

    /// Emit the `<` at `i` and lex the element it opens.
    pub(super) fn open(
        &mut self,
        bytes: &[u8],
        i: &mut u32,
        out: &mut Vec<Spanned>,
        brace_kinds: &mut Vec<BraceKind>,
    ) -> Result<(), String> {
        emit(out, Token::Lt, *i, *i + 1);
        *i += 1;
        self.stack.push(JsxCtx::Tag);
        self.run(bytes, i, out, brace_kinds)
    }

    /// The `}` of a container was just emitted: back into the element.
    pub(super) fn resume(
        &mut self,
        bytes: &[u8],
        i: &mut u32,
        out: &mut Vec<Spanned>,
        brace_kinds: &mut Vec<BraceKind>,
    ) -> Result<(), String> {
        self.stack.pop();
        self.run(bytes, i, out, brace_kinds)
    }

    fn run(
        &mut self,
        bytes: &[u8],
        i: &mut u32,
        out: &mut Vec<Spanned>,
        brace_kinds: &mut Vec<BraceKind>,
    ) -> Result<(), String> {
        if scan_element(bytes, i, out, &mut self.stack, brace_kinds)? {
            self.end = out.len();
        }
        Ok(())
    }
}

/// `function*` (or `async function*`) just ended: the `<` after it
/// starts the generator's type parameters, not an element, though `*`
/// is a token after which an expression may start.
fn generator_head(out: &[Spanned]) -> bool {
    matches!(
        out,
        [.., p, s] if p.token == Token::Function && s.token == Token::Star
    )
}

/// Does the `<` at `i` open a JSX element? Only where an expression can
/// start (the positions where a `/` would start a regex literal, or
/// after a `}` that closed a block), and only when what follows is a
/// name or the `>` of a fragment.
///
/// A generic arrow's type parameter list is told apart the way
/// TypeScript tells it apart in a `.tsx` file: after `<`, an optional
/// `const` and one identifier, a `,` or `=` makes it a type parameter
/// list; `extends` makes it one too unless the token after `extends`
/// is `=`, `>` or `/` (then `extends` is an attribute name).
fn opens_element(bytes: &[u8], i: u32, prev: Option<&Token>, rbrace_closed_block: bool) -> bool {
    let after_block = matches!(prev, Some(Token::RBrace)) && rbrace_closed_block;
    if !(regex_context(prev) || after_block) {
        return false;
    }
    let p = skip_ws(bytes, i as usize + 1);
    match bytes.get(p) {
        Some(b'>') => return true,
        Some(_) if ident_start_at(bytes, p as u32) => {}
        _ => return false,
    }
    let mut end = word_end(bytes, p);
    let mut q = skip_ws(bytes, end);
    if &bytes[p..end] == b"const" && ident_start_at(bytes, q as u32) {
        end = word_end(bytes, q);
        q = skip_ws(bytes, end);
    }
    match bytes.get(q) {
        Some(b',' | b'=') => false,
        _ if word_end(bytes, q) == q + 7 && &bytes[q..q + 7] == b"extends" => {
            let r = skip_ws(bytes, q + 7);
            matches!(bytes.get(r), Some(b'=' | b'>' | b'/'))
        }
        _ => true,
    }
}

/// Lex JSX from `i` while the innermost context is an element: stops
/// at a `{` container (the main loop takes over), at end of input, or
/// when the element this run is in closes into a container or into
/// ordinary code. Answers whether it stopped because an element closed
/// — the token after it then follows an expression.
fn scan_element(
    bytes: &[u8],
    i: &mut u32,
    out: &mut Vec<Spanned>,
    jsx: &mut Vec<JsxCtx>,
    brace_kinds: &mut Vec<BraceKind>,
) -> Result<bool, String> {
    let len = bytes.len() as u32;
    let mut closed = false;
    loop {
        let ctx = match jsx.last() {
            Some(JsxCtx::Expr) | None => return Ok(closed),
            Some(&c) => c,
        };
        if *i >= len {
            return Ok(false);
        }
        if bytes[*i as usize] == b'{' {
            emit(out, Token::LBrace, *i, *i + 1);
            *i += 1;
            brace_kinds.push(BraceKind::JsxExpr);
            jsx.push(JsxCtx::Expr);
            closed = false;
            continue;
        }
        let depth = jsx.len();
        match ctx {
            JsxCtx::Children => children_step(bytes, i, out, jsx),
            _ => tag_step(bytes, i, out, jsx, ctx)?,
        }
        // an element ends when its frame pops without a successor
        closed = jsx.len() < depth;
    }
}

/// One step between an opening tag and its closing `</`: a run of text,
/// a nested opening `<`, or the `</` that starts the closing tag.
fn children_step(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, jsx: &mut Vec<JsxCtx>) {
    let start = *i;
    if bytes[start as usize] == b'<' {
        let p = skip_ws(bytes, start as usize + 1);
        if bytes.get(p) == Some(&b'/') {
            *i = p as u32 + 1;
            emit(out, Token::LtSlash, start, *i);
            jsx.pop();
            jsx.push(JsxCtx::CloseTag);
        } else {
            *i += 1;
            emit(out, Token::Lt, start, *i);
            jsx.push(JsxCtx::Tag);
        }
        return;
    }
    let mut p = start as usize;
    while p < bytes.len() && !matches!(bytes[p], b'<' | b'{') {
        p += 1;
    }
    *i = p as u32;
    let text = String::from_utf8_lossy(&bytes[start as usize..p]).into_owned();
    emit(out, Token::JsxText(text), start, *i);
}

/// One step inside an opening or closing tag: whitespace, a comment, a
/// name part, `.` `:` `=` `/`, an attribute string, or the `>` that
/// ends the tag.
fn tag_step(
    bytes: &[u8],
    i: &mut u32,
    out: &mut Vec<Spanned>,
    jsx: &mut Vec<JsxCtx>,
    ctx: JsxCtx,
) -> Result<(), String> {
    let start = *i;
    let at = start as usize;
    let b = bytes[at];
    match b {
        b' ' | b'\t' | 0x0B | 0x0C | b'\r' | b'\n' => *i += 1,
        b'/' if bytes.get(at + 1) == Some(&b'/') => {
            let mut p = at + 2;
            while p < bytes.len() && line_terminator_at(bytes, p).is_none() {
                p += 1;
            }
            *i = p as u32;
        }
        b'/' if bytes.get(at + 1) == Some(&b'*') => {
            let Some(close) = bytes[at + 2..].windows(2).position(|w| w == b"*/") else {
                return Err(format!("unterminated block comment starting at {start}"));
            };
            *i = (at + 2 + close + 2) as u32;
        }
        b'/' | b'.' | b':' | b'=' => {
            let tok = match b {
                b'/' => Token::Slash,
                b'.' => Token::Dot,
                b':' => Token::Colon,
                _ => Token::Eq,
            };
            *i += 1;
            emit(out, tok, start, *i);
        }
        b'>' => {
            let self_closing = matches!(out.last().map(|s| &s.token), Some(Token::Slash));
            *i += 1;
            emit(out, Token::Gt, start, *i);
            jsx.pop();
            if ctx == JsxCtx::Tag && !self_closing {
                jsx.push(JsxCtx::Children);
            }
        }
        b'"' | b'\'' => {
            let Some(close) = bytes[at + 1..].iter().position(|&c| c == b) else {
                return Err(format!("unterminated JSX attribute string at {start}"));
            };
            let raw = String::from_utf8_lossy(&bytes[at + 1..at + 1 + close]).into_owned();
            *i = (at + close + 2) as u32;
            emit(out, Token::JsxString(raw), start, *i);
        }
        _ if ident_start_at(bytes, start) => {
            // JSXIdentifier: an IdentifierName that may also contain `-`
            let mut p = at;
            while p < bytes.len()
                && (is_ident_cont(bytes[p]) || bytes[p] == b'-' || bytes[p] >= 0x80)
            {
                p += 1;
            }
            *i = p as u32;
            let name = String::from_utf8_lossy(&bytes[at..p]).into_owned();
            emit(out, Token::JsxIdent(name), start, *i);
        }
        _ => return Err(format!("unexpected byte {b:#x} in a JSX tag at {start}")),
    }
    Ok(())
}

/// Skips white space and comments, as TypeScript's look-ahead does
/// when it tells a type parameter list from an element.
fn skip_ws(bytes: &[u8], mut p: usize) -> usize {
    loop {
        while p < bytes.len() && matches!(bytes[p], b' ' | b'\t' | 0x0B | 0x0C | b'\r' | b'\n') {
            p += 1;
        }
        match bytes.get(p..p + 2) {
            Some(b"//") => {
                while p < bytes.len() && !matches!(bytes[p], b'\n' | b'\r') {
                    p += 1;
                }
            }
            Some(b"/*") => match bytes[p + 2..].windows(2).position(|w| w == b"*/") {
                Some(k) => p += k + 4,
                None => return bytes.len(),
            },
            _ => return p,
        }
    }
}

fn word_end(bytes: &[u8], mut p: usize) -> usize {
    while p < bytes.len() && (is_ident_cont(bytes[p]) || bytes[p] >= 0x80) {
        p += 1;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::super::{Token, tokenize_as};
    use crate::dialect::Dialect;

    fn toks(src: &str) -> Vec<Token> {
        tokenize_as(src, false, Dialect::Tsx)
            .unwrap()
            .into_iter()
            .map(|s| s.token)
            .collect()
    }

    fn id(s: &str) -> Token {
        Token::JsxIdent(s.to_string())
    }

    fn text(s: &str) -> Token {
        Token::JsxText(s.to_string())
    }

    #[test]
    fn generator_type_parameters_stay_type_parameters() {
        for src in [
            "const g = function* <T>(xs: T[]) {}",
            "async function* <T>(x: T) {}",
        ] {
            let t = toks(src);
            assert!(t.contains(&Token::Lt), "{src}: {t:?}");
            assert!(
                !t.iter().any(|x| matches!(x, Token::JsxIdent(_))),
                "{src}: {t:?}"
            );
        }
    }

    #[test]
    fn comments_are_skipped_when_telling_type_parameters_apart() {
        for src in [
            "const f = <T /*c*/,>(x: T) => x",
            "const f = <T // c\n,>(x: T) => x",
        ] {
            let t = toks(src);
            assert!(
                !t.iter().any(|x| matches!(x, Token::JsxIdent(_))),
                "{src}: {t:?}"
            );
        }
    }

    #[test]
    fn element_with_text_child() {
        assert_eq!(
            toks("<div>hi</div>"),
            vec![
                Token::Lt,
                id("div"),
                Token::Gt,
                text("hi"),
                Token::LtSlash,
                id("div"),
                Token::Gt,
                Token::Eof
            ]
        );
    }

    #[test]
    fn child_text_keeps_a_quote() {
        assert_eq!(
            toks("<p>don't</p>"),
            vec![
                Token::Lt,
                id("p"),
                Token::Gt,
                text("don't"),
                Token::LtSlash,
                id("p"),
                Token::Gt,
                Token::Eof
            ]
        );
    }

    #[test]
    fn attribute_string_is_raw_and_container_is_ordinary_tokens() {
        assert_eq!(
            toks("<a b=\"x\\n\" c={1 + 2}/>"),
            vec![
                Token::Lt,
                id("a"),
                id("b"),
                Token::Eq,
                Token::JsxString("x\\n".to_string()),
                id("c"),
                Token::Eq,
                Token::LBrace,
                Token::Number(1.0),
                Token::Plus,
                Token::Number(2.0),
                Token::RBrace,
                Token::Slash,
                Token::Gt,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn fragment() {
        assert_eq!(
            toks("<></>"),
            vec![Token::Lt, Token::Gt, Token::LtSlash, Token::Gt, Token::Eof]
        );
    }

    #[test]
    fn member_and_namespaced_names_and_a_brace_in_a_string_child() {
        assert_eq!(
            toks("<x.y z:w=\"1\">{\"}\"}</x.y>"),
            vec![
                Token::Lt,
                id("x"),
                Token::Dot,
                id("y"),
                id("z"),
                Token::Colon,
                id("w"),
                Token::Eq,
                Token::JsxString("1".to_string()),
                Token::Gt,
                Token::LBrace,
                Token::String("}".into()),
                Token::RBrace,
                Token::LtSlash,
                id("x"),
                Token::Dot,
                id("y"),
                Token::Gt,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn generic_arrow_type_parameters_do_not_open() {
        for src in [
            "<T,>(x: T) => x",
            "<T extends object>(o: T) => o",
            "<T = string>(o: T) => o",
        ] {
            let t = toks(src);
            assert_eq!(t[0], Token::Lt, "{src}");
            assert_eq!(t[1], Token::Ident("T".to_string()), "{src}");
        }
    }

    #[test]
    fn extends_as_an_attribute_opens() {
        assert_eq!(
            toks("<T extends={1}/>"),
            vec![
                Token::Lt,
                id("T"),
                id("extends"),
                Token::Eq,
                Token::LBrace,
                Token::Number(1.0),
                Token::RBrace,
                Token::Slash,
                Token::Gt,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn a_slash_after_an_element_is_division() {
        let t = toks("x = <a/> / 2");
        assert!(t.contains(&Token::Slash) && !t.iter().any(|t| matches!(t, Token::Regex { .. })));
    }

    #[test]
    fn a_slash_after_an_element_in_a_container_is_division() {
        let t = toks("<a>{<b/> / 2}</a>");
        assert!(!t.iter().any(|t| matches!(t, Token::Regex { .. })));
        assert_eq!(t[t.len() - 4], Token::LtSlash);
    }

    #[test]
    fn ts_dialect_never_reads_jsx() {
        let ts: Vec<Token> = super::super::tokenize("const s = <string>c;")
            .unwrap()
            .into_iter()
            .map(|s| s.token)
            .collect();
        assert!(ts.contains(&Token::Ident("string".to_string())));
    }
}
