//! §16.2.2 WithClause — the import-attribute clause after a module
//! source.

use super::*;

impl<'a> Parser<'a> {
    /// §16.2.2 WithClause — `with { type: "json" }` after a module
    /// source, answered as its `(key, value)` entries in source order
    /// (empty when there is no clause). Read as a statement it became
    /// a `with` block, and once `expect_decl_end` started guarding the
    /// tail it became a SyntaxError — both wrong for source every
    /// engine accepts.
    ///
    /// A repeated AttributeKey is an early error (§16.2.2 static
    /// semantics), and the key may be spelled as a string literal.
    pub(super) fn parse_with_clause(&mut self) -> Result<Vec<(String, String)>, String> {
        if !matches!(self.peek(), Token::Ident(s) if s == "with") {
            return Ok(Vec::new());
        }
        if !matches!(self.tokens[self.pos + 1].token, Token::LBrace) {
            return Ok(Vec::new());
        }
        self.pos += 2; // consume `with` `{`
        let mut attributes: Vec<(String, String)> = Vec::new();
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
            if attributes.iter().any(|(k, _)| *k == key) {
                return Err(format!(
                    "duplicate import attribute `{key}` at {}",
                    self.at()
                ));
            }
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
            attributes.push((key, value));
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
        // is a SyntaxError of the importing module, and `type` is the
        // only one tr supports — ignoring another would read the module
        // under semantics its author did not ask for.
        if let Some((key, _)) = attributes.iter().find(|(k, _)| k != "type") {
            return Err(format!(
                "SyntaxError: AllImportAttributesSupported fails on import attribute `{key}` at {}",
                self.at()
            ));
        }
        // §16.2.2 leaves the attribute's MEANING to the host, and `type`
        // selects how the module is read. tr reads a module as source,
        // under `type: "json"` as a JSON document and under `type:
        // "text"` as the file's text (import-text); any other type it
        // cannot honour has to say so — swallowing it would answer that
        // file read as TypeScript, which is the quiet kind of wrong.
        // `type: "bytes"` (import-bytes) answers a Uint8Array over an
        // immutable ArrayBuffer, and tr has no immutable buffer to give.
        // The keys are checked first, as import() checks them.
        if let Some((_, value)) = (attributes.iter()).find(|(_, v)| v != "json" && v != "text") {
            let why = match value.as_str() {
                "bytes" => " (it needs an immutable ArrayBuffer, which tr does not have yet)",
                _ => "",
            };
            return Err(format!(
                "SyntaxError: module type \"{value}\" is not supported{why} at {}",
                self.at()
            ));
        }
        Ok(attributes)
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::Stmt;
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

    #[test]
    fn a_json_type_is_kept_on_the_declaration() {
        let src = "import d from \"./m\" with { \"type\": \"json\" };\n\
                   export * from \"./n\" with { type: \"json\" };";
        let tokens = tokenize(src).expect("tokenize");
        let ast = parse(src, &tokens).expect("parse");
        let json = vec![("type".to_string(), "json".to_string())];
        assert!(
            matches!(&ast.stmts[0], Stmt::ImportDecl { attributes, .. } if *attributes == json)
        );
        assert!(
            matches!(&ast.stmts[1], Stmt::ExportDecl { attributes, .. } if *attributes == json)
        );
    }

    #[test]
    fn another_type_is_refused() {
        let e = parse_err("import d from \"./m\" with { type: \"css\" };");
        assert!(
            e.contains("SyntaxError: module type \"css\" is not supported"),
            "{e}"
        );
    }

    #[test]
    fn a_text_type_is_kept_and_bytes_names_what_it_lacks() {
        let src = "import t from \"./a.txt\" with { type: \"text\" };";
        let tokens = tokenize(src).expect("tokenize");
        assert!(parse(src, &tokens).is_ok());
        let e = parse_err("import b from \"./a.png\" with { type: \"bytes\" };");
        assert!(e.contains("immutable ArrayBuffer"), "{e}");
    }

    #[test]
    fn an_unsupported_key_is_reported_before_the_type() {
        let e = parse_err("import d from \"./m\" with { type: \"css\", mode: \"x\" };");
        assert!(e.contains("import attribute `mode`"), "{e}");
    }

    #[test]
    fn a_local_export_takes_no_clause() {
        parse_err("const a = 1; export { a } with { type: \"json\" };");
    }
}
