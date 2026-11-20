//! Function-type annotations — `(p: T) => R` and the method-signature
//! spelling `m(p: T): R` that means the same thing.
//!
//! Both produce the `__fn(P|..)->(R)` encoding every downstream consumer
//! already reads, so a method signature in an inline object type is
//! sugar and nothing below the parser learns a new shape. The two
//! spellings differ only in their tail — `=>` versus `:` — which is why
//! the parameter list is a shared routine and the callers own the rest.
//!
//! Split out of `type_ann.rs` (2026-07-27): that file sat 27 lines under
//! the size limit, so growing it in place was not available.

use super::Parser;
use crate::ast::type_ann::{array, kw, marker};
use crate::lexer::Token;

impl Parser<'_> {
    /// `m(p: T): R` in an inline object type — a MethodSignature, which
    /// TS reads as the property `m` holding a `(p: T) => R`. Enters with
    /// the current token on `(`, having already consumed the name.
    ///
    /// An omitted return annotation is `void`, not inferred: there is no
    /// body here to infer from.
    pub(super) fn parse_method_sig_type_ann(&mut self) -> Result<String, String> {
        let (params, _) = self.parse_fn_type_param_list()?;
        let ret = if matches!(self.peek(), Token::Colon) {
            self.pos += 1;
            self.parse_type_ann()?
        } else {
            kw::void()
        };
        Ok(crate::ast::type_ann::fnsig::fn_type_ann(
            "__fn",
            &params.join("|"),
            &ret,
        ))
    }

    /// `<T, U>(p: T) => R` — a function type with type parameters.
    /// Enters on `<`.
    ///
    /// Each reference to a bound parameter reads as the reserved name
    /// `__gT<n>` minted for it (`Ast::generic_fn_type_params`), so the encoding
    /// stays the plain `__fn(..)->(..)` and the checker can still tell
    /// which lanes one type parameter ties together. Only a parameter
    /// list followed by `=>` is a generic function type: `<T>((x: T) =>
    /// T)` groups a type that cannot take type parameters.
    pub(super) fn parse_generic_fn_type_ann(&mut self) -> Result<String, String> {
        self.with_fn_type_params(|p| {
            let (params, _) = p.parse_fn_type_param_list()?;
            if !matches!(p.peek(), Token::FatArrow) {
                return Err(format!(
                    "expected `=>` in generic fn-type, got {:?} at {}",
                    p.peek(),
                    p.at()
                ));
            }
            p.pos += 1;
            let ret = p.parse_type_ann()?;
            Ok(crate::ast::type_ann::fnsig::fn_type_ann(
                "__fn",
                &params.join("|"),
                &ret,
            ))
        })
    }

    /// Read the `<T, ...>` list a signature may open with, if any, and
    /// run `body` on the parameter list that follows with the list's
    /// names bound (see [`Self::parse_generic_fn_type_ann`]). An empty
    /// list is an error, as TS reports it (TS1098).
    pub(super) fn with_fn_type_params(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<String, String>,
    ) -> Result<String, String> {
        let opens_list = matches!(self.peek(), Token::Lt);
        let decls = self.parse_type_param_list()?;
        if opens_list && decls.is_empty() {
            return Err(format!(
                "type parameter list cannot be empty at {}",
                self.at()
            ));
        }
        if !matches!(self.peek(), Token::LParen) {
            return Err(format!(
                "expected `(` to open a signature's parameters, got {:?} at {}",
                self.peek(),
                self.at()
            ));
        }
        let mark = self.generic_fn_type_params.len();
        for d in decls {
            let minted = crate::ast::generic_fn_type_params::mint(
                &mut self.ast.generic_fn_type_params,
                &self.ast.source_dunder_idents,
                &d.name,
                d.constraint.is_some(),
            );
            self.generic_fn_type_params.push((d.name, minted));
        }
        let r = body(self);
        self.generic_fn_type_params.truncate(mark);
        r
    }

    /// The reserved name a reference to `name` reads as, when a generic
    /// function type being read binds it (innermost binding wins).
    pub(super) fn generic_fn_type_param(&self, name: &str) -> Option<String> {
        let mut bound = self.generic_fn_type_params.iter().rev();
        bound.find(|(n, _)| n == name).map(|(_, m)| m.clone())
    }

    pub(super) fn parse_fn_type_ann(&mut self) -> Result<String, String> {
        let (mut params, fn_shape_pinned) = self.parse_fn_type_param_list()?;
        match self.peek() {
            Token::FatArrow => {
                // 552-03 — in an ARROW FN's return annotation (and
                // only at its top level), `(X) => …` where X cannot
                // be a parameter name (a composite type: `(() =>
                // any)`, `(T[])`) is TS ParenthesizedType even with a
                // `=>` right behind it — that arrow is the enclosing
                // arrow fn's body arrow. Everywhere else the
                // bare-type parameter grammar makes the greedy
                // fn-type read correct (`f: ((n: number) => number)
                // => number` is a fn-type taking a fn), so the
                // re-read is gated on the context flag + depth. A
                // lone bare ident stays a fn-type parameter name
                // (`(x) => void`, matching TS), and a `name:` label
                // or rest param pinned the shape already.
                if self.in_arrow_ret_ann
                    && self.type_ann_depth == 1
                    && params.len() == 1
                    && !fn_shape_pinned
                    && !params[0].chars().all(|c| c.is_alphanumeric() || c == '_')
                {
                    let inner = params.pop().expect("single grouped type");
                    return self.read_type_postfix(inner);
                }
                self.pos += 1;
            }
            t => {
                // Chunk 735 — TS ParenthesizedType: `(T)` with no
                // `=>` after the close paren is a grouped type, most
                // commonly a fn-type array `(() => string)[]`. Only a
                // single bare type re-reads this way — a `name:`
                // label or rest param pinned the fn-type shape and
                // keeps the loud error.
                if params.len() == 1 && !fn_shape_pinned {
                    let inner = params.pop().expect("single grouped type");
                    return self.read_type_postfix(inner);
                }
                return Err(format!(
                    "expected `=>` in fn-type, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        let ret = self.parse_type_ann()?;
        Ok(crate::ast::type_ann::fnsig::fn_type_ann(
            "__fn",
            &params.join("|"),
            &ret,
        ))
    }

    /// The parenthesised parameter list both spellings share. Enters on
    /// `(`, leaves just past `)`. The bool answers whether anything
    /// pinned this as a fn-type rather than a parenthesised type — only
    /// the `=>` caller can act on it, but it is computed here.
    fn parse_fn_type_param_list(&mut self) -> Result<(Vec<String>, bool), String> {
        // current token = `(`
        self.pos += 1;
        let mut params: Vec<String> = Vec::new();
        // Chunk 735 — a `name:` label, rest or this param pins the shape as
        // a fn-type; without any, a single parenthesized type can
        // re-read as TS ParenthesizedType when no `=>` follows the
        // close paren (`(() => string)[]`).
        let mut fn_shape_pinned = self.consume_fn_type_this_param()?;
        if !matches!(self.peek(), Token::RParen) {
            loop {
                // `...name: E[]` rest param (RFC 20260708-variadic) —
                // TS grammar: must be last, must be an array type.
                // Encodes as `__rest(E[])` in the param slot.
                if matches!(self.peek(), Token::DotDotDot) {
                    self.pos += 1;
                    fn_shape_pinned = true;
                    let name_then_colon = matches!(self.peek(), Token::Ident(_))
                        && matches!(
                            self.tokens.get(self.pos + 1).map(|s| &s.token),
                            Some(Token::Colon)
                        );
                    if name_then_colon {
                        self.pos += 2;
                    }
                    let pty = self.parse_type_ann()?;
                    if array::array_elem_spelled(&pty).is_none() {
                        return Err(format!(
                            "rest param type must be an array type, got `{pty}` at {}",
                            self.at()
                        ));
                    }
                    params.push(marker::rest(&pty));
                    match self.peek() {
                        Token::RParen => break,
                        t => {
                            return Err(format!(
                                "rest param must be last in fn-type params, got {t:?} at {}",
                                self.at()
                            ));
                        }
                    }
                }
                // Optional `name:` prefix on each param. Name is discarded;
                // we keep only the type. Three shapes accepted:
                //   `name: T`  — TS standard fn-type form.
                //   `name?: T` — optional param (424-01). Encodes as
                //     `__undef(T)`, the SAME spelling a value-side
                //     `(b?: string) =>` parameter carries (see
                //     `param_optional_default.rs`) — the two faces of
                //     one annotation must not disagree, and refusing
                //     the SPELLING made every program carrying a
                //     TS-idiomatic callback annotation a parse error.
                //     The arity face (a shorter call through the
                //     slot) is checker territory — 424-01 residual.
                //   `T`        — bare type, no name (fallback).
                let name_then_colon = matches!(self.peek(), Token::Ident(_))
                    && matches!(
                        self.tokens.get(self.pos + 1).map(|s| &s.token),
                        Some(Token::Colon)
                    );
                let name_question_colon = matches!(self.peek(), Token::Ident(_))
                    && matches!(
                        self.tokens.get(self.pos + 1).map(|s| &s.token),
                        Some(Token::Question)
                    )
                    && matches!(
                        self.tokens.get(self.pos + 2).map(|s| &s.token),
                        Some(Token::Colon)
                    );
                if name_question_colon {
                    self.pos += 3;
                    fn_shape_pinned = true;
                } else if name_then_colon {
                    self.pos += 2;
                    fn_shape_pinned = true;
                }
                let pty = self.parse_type_ann()?;
                let pty = crate::ast::type_ann::nullish::optional_ann(pty, name_question_colon);
                params.push(pty);
                match self.peek() {
                    Token::Comma => {
                        self.pos += 1;
                        // a trailing comma ends the list; `(T,)` is no grouped type
                        if matches!(self.peek(), Token::RParen) {
                            fn_shape_pinned = true;
                            break;
                        }
                    }
                    Token::RParen => break,
                    t => {
                        return Err(format!(
                            "expected `,` or `)` in fn-type params, got {t:?} at {}",
                            self.at()
                        ));
                    }
                }
            }
        }
        match self.peek() {
            Token::RParen => self.pos += 1,
            t => return Err(format!("expected `)`, got {t:?} at {}", self.at())),
        }
        Ok((params, fn_shape_pinned))
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::Stmt;
    use crate::ast::type_ann::fnsig::is_generic_fn_type_param;

    /// The annotation each `let` of `src` declares, in order, with each
    /// distinct `__gT<n>` respelled `$1`, `$2`, ... by first appearance.
    fn let_anns(src: &str) -> Vec<String> {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let ast = crate::parser::parse(src, &tokens).expect("parse");
        let mut seen: Vec<String> = Vec::new();
        ast.stmts
            .iter()
            .filter_map(|s| match s {
                Stmt::LetDecl { type_ann, .. } => type_ann.clone(),
                _ => None,
            })
            .map(|ann| respell(&ann, &mut seen))
            .collect()
    }

    fn respell(ann: &str, seen: &mut Vec<String>) -> String {
        let mut out = String::new();
        let mut word = String::new();
        for c in ann.chars().chain(std::iter::once(' ')) {
            if c.is_ascii_alphanumeric() || c == '_' || c == '%' {
                word.push(c);
                continue;
            }
            if is_generic_fn_type_param(&word) {
                let at = seen.iter().position(|w| *w == word).unwrap_or_else(|| {
                    seen.push(word.clone());
                    seen.len() - 1
                });
                out.push_str(&format!("${}", at + 1));
            } else {
                out.push_str(&word);
            }
            word.clear();
            out.push(c);
        }
        out.pop();
        out
    }

    fn parses(src: &str) -> bool {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        crate::parser::parse(src, &tokens).is_ok()
    }

    #[test]
    fn generic_fn_type_reads_its_params_as_reserved_names() {
        assert_eq!(
            let_anns("let f: <T>(x: T, n: number) => T[] = null as any;"),
            ["__fn($1|number)->($1[])"]
        );
    }

    #[test]
    fn generic_fn_type_after_colon_without_space() {
        assert_eq!(
            let_anns("let f:<T, U extends T = T>(x: T) => U = null as any;"),
            ["__fn($1)->($2)"]
        );
    }

    #[test]
    fn bound_names_end_with_their_signature() {
        // the outer `T` names an alias the inner signature shadows
        assert_eq!(
            let_anns("type T = string; let f: (g: <T>(x: T) => T, y: T) => T = null as any;"),
            ["__fn(__fn($1)->($1)|T)->(T)"]
        );
    }

    #[test]
    fn nested_generic_fn_type_sees_outer_params() {
        assert_eq!(
            let_anns("let f: <T>(x: T) => <T>(y: T) => T = null as any;"),
            ["__fn($1)->(__fn($2)->($2))"]
        );
    }

    #[test]
    fn each_signature_mints_its_own_names() {
        assert_eq!(
            let_anns("let f: <T>(x: T) => T = null as any; let g: <T>(x: T) => T = f;"),
            ["__fn($1)->($1)", "__fn($2)->($2)"]
        );
    }

    #[test]
    fn generic_method_signature_in_an_object_type() {
        let anns = let_anns("let o: { pick<T>(a: T, b: number): T } = null as any;");
        assert_eq!(anns.len(), 1);
        assert!(anns[0].contains("($1|number)->($1)"), "{}", anns[0]);
    }

    #[test]
    fn type_params_need_a_parameter_list() {
        assert!(!parses("let f: <T> = null as any;"));
    }

    #[test]
    fn an_empty_type_parameter_list_is_an_error() {
        assert!(!parses("let f: <>(x: number) => number = null as any;"));
    }

    #[test]
    fn a_grouped_type_cannot_take_type_parameters() {
        assert!(!parses("let f: <T>((x: T) => T) = null as any;"));
    }

    #[test]
    fn a_trailing_comma_ends_the_parameter_list() {
        assert_eq!(
            let_anns("let f: (a: string,\n) => string = null as any;"),
            ["__fn(string)->(string)"]
        );
        assert_eq!(
            let_anns("let g: (number,) => void = null as any;"),
            ["__fn(number)->(void)"]
        );
        assert!(!parses("let h: (number,) = null as any;"));
        assert!(!parses("let k: (a: number,,) => void = null as any;"));
    }
}
