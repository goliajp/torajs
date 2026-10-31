//! §16.2.2 WithClause — the import-attribute clause after a module
//! source.

use super::*;

impl<'a> Parser<'a> {
    /// §16.2.2 WithClause — `with { type: "json" }` after a module
    /// source. The attributes select how the host reads the module, so
    /// nothing here can act on them until there is more than one module
    /// type to select; what matters now is that the clause belongs to
    /// the declaration. Read as a statement it became a `with` block,
    /// and once `expect_decl_end` started guarding the tail it became a
    /// SyntaxError — both wrong for source every engine accepts.
    ///
    /// A repeated AttributeKey is an early error (§16.2.2 static
    /// semantics), and the key may be spelled as a string literal.
    pub(super) fn parse_with_clause(&mut self) -> Result<(), String> {
        if !matches!(self.peek(), Token::Ident(s) if s == "with") {
            return Ok(());
        }
        if !matches!(self.tokens[self.pos + 1].token, Token::LBrace) {
            return Ok(());
        }
        self.pos += 2; // consume `with` `{`
        let mut keys: Vec<String> = Vec::new();
        while !matches!(self.peek(), Token::RBrace) {
            let key = match self.peek() {
                Token::Ident(n) => n.clone(),
                Token::String(s) => s.to_string_lossy_owned(),
                // §16.2.2 AttributeKey is `IdentifierName |
                // StringLiteral`, and IdentifierName admits every
                // reserved word. `type` — the one key the proposal's
                // own examples use, and the only one with a defined
                // meaning today — lexes as a keyword, so the two-arm
                // list above refused `with { type: "json" }` outright.
                // `keyword_property_name` is the table four other
                // property-name positions already share; its own doc
                // records that each of them used to carry a private
                // list that drifted. This was the fifth.
                t => match Self::keyword_property_name(t) {
                    Some(k) => k.to_string(),
                    None => {
                        return Err(format!(
                            "expected an import-attribute key, got {t:?} at {}",
                            self.at()
                        ));
                    }
                },
            };
            self.pos += 1;
            if keys.contains(&key) {
                return Err(format!(
                    "duplicate import attribute `{key}` at {}",
                    self.at()
                ));
            }
            keys.push(key.clone());
            if !matches!(self.peek(), Token::Colon) {
                return Err(format!(
                    "expected `:` after an import-attribute key, got {:?} at {}",
                    self.peek(),
                    self.at()
                ));
            }
            self.pos += 1;
            let value = match self.peek() {
                Token::String(s) => s.to_string_lossy_owned(),
                t => {
                    return Err(format!(
                        "an import-attribute value must be a string literal, got {t:?} at {}",
                        self.at()
                    ));
                }
            };
            self.pos += 1;
            // §16.2.2 leaves the attribute's MEANING to the host, and
            // `type` is the one key with a defined effect: it selects
            // how the module is read. tr reads every module as source,
            // so a `type` it cannot honour has to say so — swallowing
            // the clause would answer a JSON file parsed as
            // TypeScript, which is the quiet kind of wrong.
            if key == "type" {
                return Err(format!(
                    "`type: \"{value}\"` module records are not yet supported at {}",
                    self.at()
                ));
            }
            if matches!(self.peek(), Token::Comma) {
                self.pos += 1;
            } else {
                break;
            }
        }
        if !matches!(self.peek(), Token::RBrace) {
            return Err(format!(
                "expected `}}` to close an import-attribute clause, got {:?} at {}",
                self.peek(),
                self.at()
            ));
        }
        self.pos += 1;
        // AllImportAttributesSupported: a key the host does not support
        // is a SyntaxError of the importing module, and tr supports
        // none — ignoring the clause would read the module under
        // semantics its author did not ask for.
        if let Some(key) = keys.first() {
            return Err(format!(
                "SyntaxError: AllImportAttributesSupported fails on import attribute `{key}` at {}",
                self.at()
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::lexer::tokenize;
    use crate::parser::parse;

    fn parse_err(src: &str) -> String {
        let tokens = tokenize(src).expect("tokenize");
        parse(src, &tokens).expect_err("a parse error")
    }

    #[test]
    fn unsupported_attribute_key_is_a_syntax_error() {
        let e = parse_err("import { a } from \"./m\" with { test262: \"\" };");
        assert!(
            e.contains("AllImportAttributesSupported fails on import attribute `test262`"),
            "{e}"
        );
    }

    #[test]
    fn reserved_word_and_string_keys_name_the_attribute() {
        let e = parse_err("import \"./m\" with { if: \"a\", for: \"b\" };");
        assert!(e.contains("import attribute `if`"), "{e}");
        let e = parse_err("export * from \"./m\" with { \"k-1\": \"a\" };");
        assert!(e.contains("import attribute `k-1`"), "{e}");
    }

    #[test]
    fn duplicate_key_is_reported_before_support() {
        let e = parse_err("import \"./m\" with { a: \"x\", a: \"y\" };");
        assert!(e.contains("duplicate import attribute `a`"), "{e}");
    }

    #[test]
    fn empty_clause_parses() {
        let src = "import \"./m\" with {};";
        let tokens = tokenize(src).expect("tokenize");
        assert!(parse(src, &tokens).is_ok());
    }
}
