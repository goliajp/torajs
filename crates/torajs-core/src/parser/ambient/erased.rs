//! `declare <declaration>` in a TypeScript source. An ambient
//! declaration tells the type checker that something exists elsewhere
//! and has no runtime existence, so it parses to an empty statement; a
//! later read of its name resolves like a read of any undeclared name
//! (the global object, else a ReferenceError). The declared type is not
//! trusted: nothing proves the shape of a value this program did not
//! create.
//!
//! `declare` is a modifier only with a declaration keyword on the same
//! line. An identifier followed on its line by one of those keywords is
//! a syntax error in JavaScript, so no program changes meaning. Class,
//! namespace and module bodies are skipped by bracket matching and are
//! not checked. Nothing here registers a name or adds an expression, so
//! an erased declaration leaves no trace in the tree.

use super::super::*;

/// What the declaration behind `declare` is.
enum Ambient {
    Vars,
    Function,
    Class,
    Scope,
    TypeOnly,
}

impl Parser<'_> {
    /// Called with the cursor on a `declare` that has a token after it
    /// on the same line. `None` leaves the word to the enum head
    /// (`declare enum`, `declare const enum`) or to the expression
    /// statement.
    pub(in crate::parser) fn try_erase_declare(&mut self) -> Option<Result<Stmt, String>> {
        let tok = |p: &Self, i: usize| p.tokens.get(p.pos + i).map(|t| &t.token);
        let word = |t: Option<&Token>, w: &str| matches!(t, Some(Token::Ident(s)) if s == w);
        let kind = match tok(self, 1)? {
            Token::Const if word(tok(self, 2), "enum") => return None,
            Token::Const | Token::Let | Token::Var => Ambient::Vars,
            Token::Function | Token::Async => Ambient::Function,
            Token::Class => Ambient::Class,
            Token::Ident(w)
                if w == "abstract"
                    && matches!(tok(self, 2), Some(Token::Class))
                    && !self.has_newline_before(self.pos + 2) =>
            {
                Ambient::Class
            }
            Token::Ident(w) if matches!(w.as_str(), "namespace" | "module" | "global") => {
                Ambient::Scope
            }
            Token::Type => Ambient::TypeOnly,
            Token::Ident(w) if w == "interface" => Ambient::TypeOnly,
            _ => return None,
        };
        // a statement body is not an ambient context; the declaration
        // right behind a module-level `export` still is the top level
        if self.stmt_depth != 1 && !self.enum_exported() {
            return Some(Err(format!(
                "type error: modifiers cannot appear here: `declare` belongs to a top-level declaration (TS1184) at {}",
                self.at()
            )));
        }
        self.pos += 1;
        Some(match kind {
            Ambient::Vars => self.erase_vars(),
            Ambient::Function => self.erase_function(),
            Ambient::Class => self.erase_class(),
            Ambient::Scope => self.erase_scope(),
            Ambient::TypeOnly => self.parse_stmt_dispatch(),
        })
    }

    /// `const` / `let` / `var` and its declarators: each a name with an
    /// optional type and, on a `const` without a type, a literal
    /// initializer.
    fn erase_vars(&mut self) -> Result<Stmt, String> {
        let is_const = matches!(self.peek(), Token::Const);
        self.pos += 1;
        loop {
            match self.peek() {
                Token::Ident(_) | Token::EscapedIdent(_) => self.pos += 1,
                Token::LBrace | Token::LBracket => {
                    return Err(format!(
                        "a destructuring pattern in an ambient declaration is not accepted at {}",
                        self.at()
                    ));
                }
                t => {
                    return Err(format!(
                        "expected a variable name, got {t:?} at {}",
                        self.at()
                    ));
                }
            }
            let typed = matches!(self.peek(), Token::Colon);
            if typed {
                self.pos += 1;
                self.parse_type_ann()?;
            }
            if matches!(self.peek(), Token::Eq) {
                self.pos += 1;
                self.skip_ambient_init(is_const && !typed)?;
            }
            if !matches!(self.peek(), Token::Comma) {
                break;
            }
            self.pos += 1;
        }
        self.expect_asi_end("an ambient variable declaration")?;
        Ok(Stmt::Block(Vec::new()))
    }

    /// The initializer of an ambient declarator: only a `const` without
    /// a type annotation has one, and only a literal or an enum member
    /// reference, which TypeScript reads as the declared type.
    fn skip_ambient_init(&mut self, literal_ok: bool) -> Result<(), String> {
        if !literal_ok {
            return Err(format!(
                "type error: initializers are not allowed in ambient contexts (TS1039) at {}",
                self.at()
            ));
        }
        let len = self.ambient_literal_len();
        let after = self.tokens.get(self.pos + len).map(|t| &t.token);
        let ends = matches!(
            after,
            None | Some(Token::Comma | Token::Semi | Token::RBrace | Token::Eof)
        ) || self.has_newline_before(self.pos + len);
        if len == 0 || !ends {
            return Err(format!(
                "type error: a `const` initializer in an ambient context must be a string or numeric literal or literal enum reference (TS1254) at {}",
                self.at()
            ));
        }
        self.pos += len;
        Ok(())
    }

    /// Tokens in the literal at the cursor: a string, a template with no
    /// substitution, a number (negated or not), a bigint, `true`,
    /// `false`, or a dotted enum member reference. 0 for anything else.
    fn ambient_literal_len(&self) -> usize {
        let tok = |i: usize| self.tokens.get(self.pos + i).map(|t| &t.token);
        match tok(0) {
            Some(Token::String(_) | Token::Number(_) | Token::BigInt { .. }) => 1,
            Some(Token::True | Token::False) => 1,
            Some(Token::Template { parts }) => usize::from(
                parts
                    .iter()
                    .all(|p| matches!(p, lexer::TemplatePart::Lit { .. })),
            ),
            Some(Token::Minus) if matches!(tok(1), Some(Token::Number(_))) => 2,
            Some(Token::Ident(_)) => {
                let mut n = 1;
                while matches!(tok(n), Some(Token::Dot))
                    && matches!(tok(n + 1), Some(Token::Ident(_)))
                {
                    n += 2;
                }
                if n > 1 { n } else { 0 }
            }
            _ => 0,
        }
    }

    /// `function name<T>(params): R` ending where the statement does;
    /// the parameter list is skipped as one bracket group.
    fn erase_function(&mut self) -> Result<Stmt, String> {
        if matches!(self.peek(), Token::Async) {
            return Err(format!(
                "type error: the `async` modifier cannot be used in an ambient context (TS1040) at {}",
                self.at()
            ));
        }
        self.pos += 1;
        if matches!(self.peek(), Token::Star) {
            return Err(format!(
                "type error: generators are not allowed in an ambient context (TS1221) at {}",
                self.at()
            ));
        }
        match self.peek() {
            Token::Ident(_) | Token::EscapedIdent(_) => self.pos += 1,
            t => {
                return Err(format!(
                    "expected a function name, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        if matches!(self.peek(), Token::Lt) {
            self.parse_fn_type_params()?;
        }
        if !matches!(self.peek(), Token::LParen) {
            return Err(format!(
                "expected `(`, got {:?} at {}",
                self.peek(),
                self.at()
            ));
        }
        self.pos = self.group_end(self.pos);
        if matches!(self.peek(), Token::Colon) {
            self.pos += 1;
            self.parse_type_ann()?;
        }
        // a `{` even on the next line opens a body, as TypeScript reads it
        if matches!(self.peek(), Token::LBrace) {
            return Err(format!(
                "type error: an implementation cannot be declared in ambient contexts (TS1183) at {}",
                self.at()
            ));
        }
        self.expect_asi_end("an ambient function declaration")?;
        Ok(Stmt::Block(Vec::new()))
    }

    /// `[abstract] class Name<T> extends B implements I { … }`: skipped
    /// to the end of the body, the first `{` outside type arguments.
    fn erase_class(&mut self) -> Result<Stmt, String> {
        let mut angle = 0i32;
        let mut i = self.pos;
        loop {
            match self.tokens.get(i).map(|t| &t.token) {
                None | Some(Token::Eof | Token::Semi) => {
                    self.pos = i.min(self.tokens.len() - 1);
                    return Err(format!("expected a class body at {}", self.at()));
                }
                Some(Token::Lt) => angle += 1,
                Some(Token::Gt) => angle -= 1,
                Some(Token::ShrShr) => angle -= 2,
                Some(Token::ShrShrShr) => angle -= 3,
                Some(Token::LBrace) if angle <= 0 => break,
                Some(Token::LParen | Token::LBracket | Token::LBrace) => {
                    i = self.group_end(i);
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
        self.pos = self.group_end(i);
        Ok(Stmt::Block(Vec::new()))
    }

    /// `namespace A.B { … }`, `module A.B { … }`, `module "m" { … }`,
    /// `module "m";` and `global { … }`, skipped to the end of the body.
    fn erase_scope(&mut self) -> Result<Stmt, String> {
        let global = matches!(self.peek(), Token::Ident(w) if w == "global");
        let module = matches!(self.peek(), Token::Ident(w) if w == "module");
        self.pos += 1;
        if module && matches!(self.peek(), Token::String(_)) {
            self.pos += 1;
            if !matches!(self.peek(), Token::LBrace) {
                self.expect_asi_end("an ambient module declaration")?;
                return Ok(Stmt::Block(Vec::new()));
            }
        } else if !global {
            loop {
                match self.peek() {
                    Token::Ident(_) => self.pos += 1,
                    t => {
                        return Err(format!(
                            "expected a namespace name, got {t:?} at {}",
                            self.at()
                        ));
                    }
                }
                if !matches!(self.peek(), Token::Dot) {
                    break;
                }
                self.pos += 1;
            }
        }
        if !matches!(self.peek(), Token::LBrace) {
            return Err(format!(
                "expected `{{`, got {:?} at {}",
                self.peek(),
                self.at()
            ));
        }
        self.pos = self.group_end(self.pos);
        Ok(Stmt::Block(Vec::new()))
    }
}
