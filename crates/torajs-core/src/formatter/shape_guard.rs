//! The third exit check: constructs the parser leaves no node for.
//!
//! A template literal with substitutions comes out of the parser as a
//! `+` chain over `String(…)` calls, an async function as a plain one,
//! and `await e` as a property read on `e`. None of them can be written
//! back, and the rewrites are other programs: `String(sym)` does not
//! throw where the template does, and a call to an async function no
//! longer returns a promise. So the source and the output each count
//! these constructs (templates with substitutions, and the words
//! `async` and `await` as tokens, which the formatter prints unchanged
//! wherever they are names); any difference in the file's totals
//! refuses it, located at the first top-level statement whose counts
//! differ. Totals decide and statements only locate, so code the parser
//! moves between statements is not refused for moving.

use super::Formatter;
use super::name_guard::token_words;
use crate::lexer::{self, Spanned, TemplatePart, Token};
use crate::parser::StmtGap;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Shapes {
    templates: u32,
    asyncs: u32,
    awaits: u32,
}

impl Shapes {
    fn add(&mut self, text: &str, toks: &[Spanned]) {
        token_words(text, toks, &mut |w| match w {
            "async" => self.asyncs += 1,
            "await" => self.awaits += 1,
            _ => {}
        });
        self.add_templates(toks);
    }

    fn add_templates(&mut self, toks: &[Spanned]) {
        for t in toks {
            if let Token::Template { parts } = &t.token {
                let mut substituted = false;
                for p in parts {
                    if let TemplatePart::Expr(inner) = p {
                        substituted = true;
                        self.add_templates(inner);
                    }
                }
                self.templates += u32::from(substituted);
            }
        }
    }

    fn sum(v: &[Shapes]) -> Shapes {
        v.iter().fold(Shapes::default(), |a, s| Shapes {
            templates: a.templates + s.templates,
            asyncs: a.asyncs + s.asyncs,
            awaits: a.awaits + s.awaits,
        })
    }
}

impl Formatter<'_> {
    /// Refuse the file if the output holds fewer or more of the counted
    /// constructs than `tokens`, the source's. `rows` are the source's
    /// top-level statements; `ends[i]` is where the output of AST
    /// statement `i` ends. A statement the parser synthesized has no
    /// row and is counted with the statement it precedes.
    pub(super) fn check_shapes(&mut self, tokens: &[Spanned], rows: &[StmtGap], ends: &[usize]) {
        let Some(first) = rows.first() else {
            return;
        };
        let mut src = vec![Shapes::default(); rows.len()];
        for t in tokens {
            let k = rows.partition_point(|r| r.start <= t.span.start);
            src[k.saturating_sub(1)].add(self.source, std::slice::from_ref(t));
        }
        let mut out = Vec::with_capacity(rows.len());
        let mut from = 0;
        for (k, r) in rows.iter().enumerate() {
            let to = if k + 1 == rows.len() {
                self.out.len()
            } else {
                ends[r.stmt]
            };
            let text = &self.out[from..to];
            // an output that does not tokenize is refused by the name check
            let Ok(toks) = lexer::tokenize(text) else {
                return;
            };
            let mut s = Shapes::default();
            s.add(text, &toks);
            out.push(s);
            from = to;
        }
        if Shapes::sum(&src) == Shapes::sum(&out) {
            return;
        }
        let at = (0..rows.len())
            .find(|&k| src[k] != out[k])
            .map_or(first.start, |k| rows[k].start);
        if self.refused.as_ref().is_none_or(|(p, _)| at < *p) {
            self.refused = Some((at, "rewritten statement".to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FormatError, format};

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
    fn a_construct_the_output_loses_refuses_the_file() {
        let cases = [
            // the template's `String(…)` would pass the name check
            (
                "let i = 1\nlet s = String(i)\nconsole.log(`a${i}b`, s)\n",
                3,
            ),
            (
                "let i = 1\nlet String = (v: number) => 0\nlet t = `a${i}`\n",
                3,
            ),
            // a template nested in a substitution
            ("let i = 1\nlet String = 0\nlet t = `a${`b${i}`}`\n", 3),
            ("let a = 1\nasync function f() {\n  return 1\n}\n", 2),
            ("let a = 1\nconst f = async () => 1\n", 2),
            (
                "async function g() {\n  return 1\n}\nasync function h() {\n  const value = await g()\n  return value\n}\n",
                1,
            ),
        ];
        for (src, line) in cases {
            assert_eq!(refused_at(src), line, "{src}");
        }
    }

    #[test]
    fn names_and_plain_templates_are_written() {
        for (src, out) in [
            ("let async = 1\nconsole.log(async)\n", None),
            ("let s = `abc`\n", Some("let s = 'abc'\n")),
            ("let o = { async: 1 }\nconsole.log(o.async)\n", None),
        ] {
            assert_eq!(format(src).expect("fmt"), out.unwrap_or(src), "{src}");
        }
    }
}
