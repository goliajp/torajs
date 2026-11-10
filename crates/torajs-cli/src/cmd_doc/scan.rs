//! Reading declaration headers back off the token stream. The AST
//! keeps types in the checker's own encoding (`__fn(..)` and the
//! like), so a signature is printed from the text the program wrote:
//! token spans give the pieces, and the parser's recorded type
//! annotation spans say exactly where each annotation ends.

use torajs_core::lexer::{Span, Spanned};

pub(super) struct Src<'a> {
    pub text: &'a str,
    pub toks: &'a [Spanned],
    /// the parser's recorded annotation spans, sorted by start
    type_spans: Vec<Span>,
    /// byte offset of each line's first character
    line_starts: Vec<u32>,
}

impl<'a> Src<'a> {
    pub fn new(text: &'a str, toks: &'a [Spanned], type_spans: &[Span]) -> Self {
        let mut type_spans = type_spans.to_vec();
        type_spans.sort_by_key(|s| s.start);
        let line_starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i as u32 + 1))
            .collect();
        Src {
            text,
            toks,
            type_spans,
            line_starts,
        }
    }

    /// The text of token `i`, empty past the end.
    pub fn t(&self, i: usize) -> &'a str {
        self.toks.get(i).map_or("", |s| {
            &self.text[s.span.start as usize..s.span.end as usize]
        })
    }

    /// The index of the first token starting at or after `byte`.
    pub fn tok_at(&self, byte: u32) -> usize {
        self.toks.partition_point(|s| s.span.start < byte)
    }

    /// Tokens `i..j` as written, each run of whitespace or comments
    /// between two of them read as one space. A header broken over
    /// lines reads as one line: no space inside `(` `[` `<` at a line
    /// break, and a trailing comma before the closing one dropped.
    pub fn slice(&self, i: usize, j: usize) -> String {
        let j = j.min(self.toks.len());
        let mut out = String::new();
        for k in i..j {
            let closes = |at: usize| at < j && matches!(self.t(at), ")" | "]" | ">");
            if self.t(k) == "," && closes(k + 1) && self.newline_before(k + 1) {
                continue;
            }
            let gap = k > i && self.toks[k - 1].span.end < self.toks[k].span.start;
            if gap
                && !(self.newline_before(k)
                    && (matches!(self.t(k - 1), "(" | "[" | "<") || closes(k)))
            {
                out.push(' ');
            }
            out.push_str(self.t(k));
        }
        out
    }

    /// Whether a line break separates token `k` from the one before.
    pub fn newline_before(&self, k: usize) -> bool {
        k > 0
            && k < self.toks.len()
            && self.text[self.toks[k - 1].span.end as usize..self.toks[k].span.start as usize]
                .contains('\n')
    }

    /// The token after the bracket that closes the `(`, `[` or `{` at
    /// `i`, never past `end`.
    pub fn after_bracket(&self, i: usize, end: usize) -> usize {
        let mut depth = 0i32;
        for k in i..end {
            match self.t(k) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth -= 1;
                    if depth == 0 {
                        return k + 1;
                    }
                }
                _ => {}
            }
        }
        end
    }

    /// The token after the `>` that closes the `<` at `i`.
    pub fn after_angle(&self, i: usize, end: usize) -> usize {
        let mut depth = 0i32;
        let mut k = i;
        while k < end {
            match self.t(k) {
                "<" => depth += 1,
                ">" => depth -= 1,
                ">>" => depth -= 2,
                ">>>" => depth -= 3,
                "(" | "[" | "{" => {
                    k = self.after_bracket(k, end);
                    continue;
                }
                _ => {}
            }
            k += 1;
            if depth <= 0 {
                return k;
            }
        }
        end
    }

    /// The token after a type annotation starting at token `i`. A
    /// recorded span answers exactly; otherwise the type runs to the
    /// first `,` `;` `=` or closing bracket outside its own brackets,
    /// or to a `{` when `brace_stops` (a return type before a body).
    pub fn type_end(&self, i: usize, end: usize, brace_stops: bool) -> usize {
        let Some(tok) = self.toks.get(i) else {
            return end;
        };
        let at = tok.span.start;
        let idx = self.type_spans.partition_point(|s| s.start < at);
        if let Some(sp) = self.type_spans.get(idx).filter(|s| s.start == at) {
            return self.tok_at(sp.end).min(end);
        }
        let mut k = i;
        while k < end {
            match self.t(k) {
                "{" if brace_stops => return k,
                "(" | "[" | "{" => k = self.after_bracket(k, end),
                "<" => k = self.after_angle(k, end),
                "," | ";" | "=" | ")" | "]" | "}" => return k,
                _ => k += 1,
            }
        }
        end
    }

    /// Splits `i..end` at the `,` outside brackets and annotations.
    pub fn split_commas(&self, i: usize, end: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let (mut from, mut k) = (i, i);
        while k < end {
            match self.t(k) {
                "(" | "[" | "{" => k = self.after_bracket(k, end),
                "<" => k = self.after_angle(k, end),
                ":" => k = self.type_end(k + 1, end, false),
                "," => {
                    out.push((from, k));
                    k += 1;
                    from = k;
                }
                _ => k += 1,
            }
        }
        if from < end {
            out.push((from, end));
        }
        out
    }

    /// The JSDoc block closest above `at`, within `from..at`, with its
    /// `/**`, `*/` and each line's leading `*` taken off. The gap holds
    /// only comments and whitespace; it is read comment by comment, so
    /// a `/**` inside a line comment or another block opens nothing.
    pub fn doc_before(&self, from: u32, at: u32) -> Option<String> {
        let mut rest = &self.text[from as usize..at as usize];
        let mut last = None;
        while let Some(i) = rest.find('/') {
            rest = &rest[i..];
            if rest.starts_with("//") {
                rest = rest.find('\n').map_or("", |n| &rest[n..]);
            } else if let Some(body) = rest.strip_prefix("/*") {
                let close = body.find("*/")?;
                if let Some(doc) = body[..close].strip_prefix('*') {
                    last = Some(doc);
                }
                rest = &body[close + 2..];
            } else {
                rest = &rest[1..];
            }
        }
        let mut lines: Vec<&str> = last?
            .lines()
            .map(|l| {
                let l = l.trim();
                let l = l.strip_prefix('*').unwrap_or(l);
                l.strip_prefix(' ').unwrap_or(l).trim_end()
            })
            .collect();
        while lines.first().is_some_and(|l| l.is_empty()) {
            lines.remove(0);
        }
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// Whether token `k` lies in a type annotation the parser recorded.
    pub fn in_type(&self, k: usize) -> bool {
        let at = self.toks[k].span.start;
        self.type_spans.iter().any(|s| s.start <= at && at < s.end)
    }

    /// 1-based line and column of byte `at`.
    pub fn line_col(&self, at: u32) -> (u32, u32) {
        let line = self.line_starts.partition_point(|&s| s <= at);
        let start = self.line_starts[line - 1] as usize;
        let col = self.text[start..at as usize].chars().count() as u32 + 1;
        (line as u32, col)
    }
}
