//! The exit every top-level statement leaves the formatter through.
//!
//! The parser rewrites the program in place: private names, loop
//! sources, spread helpers, class expressions and the like come out of
//! it under names the source never held. The formatter prints the
//! rewritten tree, so such a name in its output means the output is a
//! different program, or one that does not parse. There is no list of
//! those names to check against; the source itself is the list. Every
//! identifier and keyword in the output must be one the source holds
//! (a `const` printed as `let` is caught the same way), and every word
//! starting with `__` anywhere in the output, string literals and
//! annotations included, must appear in the source as well.

use std::collections::HashSet;

use super::Formatter;
use crate::lexer::{self, Spanned, TemplatePart, Token};

/// What the source spells: its identifiers and keywords, and its `__`
/// words.
pub(super) struct SourceNames<'a> {
    words: HashSet<&'a str>,
    marker_words: HashSet<&'a str>,
}

impl<'a> SourceNames<'a> {
    pub(super) fn new(source: &'a str, tokens: &'a [Spanned]) -> Self {
        let mut words = HashSet::new();
        token_words(source, tokens, &mut |w| {
            words.insert(w);
        });
        Self {
            words,
            marker_words: marker_words(source).collect(),
        }
    }
}

/// Every identifier and keyword among `toks`, template substitutions
/// included: an identifier by its name with escapes resolved, a
/// keyword as `text` spells it.
pub(super) fn token_words<'t>(text: &'t str, toks: &'t [Spanned], f: &mut impl FnMut(&'t str)) {
    for t in toks {
        match &t.token {
            Token::Ident(n)
            | Token::EscapedIdent(n)
            | Token::PrivateIdent(n)
            | Token::JsxIdent(n) => f(n),
            Token::Template { parts, .. } => {
                for p in parts {
                    if let TemplatePart::Expr(inner) = p {
                        token_words(text, inner, f);
                    }
                }
            }
            Token::String(_)
            | Token::Number(_)
            | Token::BigInt { .. }
            | Token::Regex { .. }
            | Token::JsxText(_)
            | Token::JsxString(_) => {}
            _ => {
                let s = &text[t.span.start as usize..t.span.end as usize];
                if s.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    f(s);
                }
            }
        }
    }
}

impl Formatter<'_> {
    /// Refuse the file if the output written since `start` holds a
    /// name the source does not. `pos` locates the statement.
    pub(super) fn check_names(&mut self, names: &SourceNames<'_>, start: usize, pos: u32) {
        if self.refused.is_some() {
            return;
        }
        let text = &self.out[start..];
        let mut foreign = marker_words(text).any(|w| !names.marker_words.contains(w));
        if !foreign {
            match lexer::tokenize(text) {
                Ok(toks) => token_words(text, &toks, &mut |w| {
                    foreign |= !names.words.contains(w);
                }),
                Err(_) => foreign = true,
            }
        }
        if foreign {
            self.refused = Some((pos, "rewritten statement".to_string()));
        }
    }
}

fn is_word_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c == b'%'
}

/// Every word of `text` that starts with `__` where an identifier can
/// start (`a__b` and `$__x` hold none). A word runs over identifier
/// characters and `%`, which the parser uses inside the names it makes.
pub(super) fn marker_words(text: &str) -> impl Iterator<Item = &str> {
    let b = text.as_bytes();
    let mut i = 0;
    std::iter::from_fn(move || {
        while i + 1 < b.len() {
            let start = i;
            let at_start = start == 0 || !is_word_byte(b[start - 1]);
            if at_start && b[start] == b'_' && b[start + 1] == b'_' {
                i += 2;
                while i < b.len() && is_word_byte(b[i]) {
                    i += 1;
                }
                return Some(&text[start..i]);
            }
            i += 1;
        }
        None
    })
}

#[cfg(test)]
mod tests {
    use super::super::{FormatError, format};
    use super::*;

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
    fn a_name_the_parser_made_refuses_the_file() {
        let cases = [
            // private name
            (
                "class C {\n  #x = 1\n  get() {\n    return this.#x\n  }\n}\n",
                1,
            ),
            // for-of source temporary
            (
                "const m = new Map<string, number>()\nfor (const v of m.values()) {\n  console.log(v)\n}\n",
                2,
            ),
            // object rest, written as an object literal key
            ("const o = { a: 1, b: 2 }\nconst { a, ...rest } = o\n", 2),
            // class expression, whose name holds `%`
            ("const K = class {\n  m() {\n    return 1\n  }\n}\n", 1),
            // `in` lowered to a helper call
            ("var arr = [1, 2, 3]\nconsole.log('1' in arr)\n", 2),
            // a name without `__`: the template literal's conversion
            ("let i = 1\nconsole.log(`a${i}`)\n", 2),
        ];
        for (src, line) in cases {
            assert_eq!(refused_at(src), line, "{src}");
        }
    }

    #[test]
    fn names_the_source_holds_are_written() {
        for src in [
            "let __x = 1\nconsole.log(__x, '__y')\n",
            "let a__b = 1\nlet $__c = a__b\n",
        ] {
            assert_eq!(format(src).expect("fmt"), src);
        }
    }

    #[test]
    fn marker_words_start_where_an_identifier_can() {
        let ws: Vec<_> = marker_words("x = __a + b__c + $__d + '__e%1' + (__f)").collect();
        assert_eq!(ws, ["__a", "__e%1", "__f"]);
        assert_eq!(marker_words("__").collect::<Vec<_>>(), ["__"]);
        assert_eq!(marker_words("_").count(), 0);
    }
}
