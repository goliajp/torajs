//! The modifiers only a class field takes: `readonly`, and the TS
//! `declare` (`declare x: T;`).
//!
//! A declared field states the type of a property and defines nothing
//! at run time: no initializer runs and no property is created, so a
//! subclass that declares an inherited field keeps the parent's slot
//! and the value the parent gave it. The declared type is only compared
//! with the parent's; a read goes through the parent's slot. The parser
//! records the field in the class's field list like any redeclaration
//! and marks it in `FieldModifiers::declared`;
//! `desugar_classes_field_redecl` leaves it undefined-free, and the
//! field flattening compares its type with the parent's. While a member
//! is parsed, `Parser::class_member_declare` says whether its prefix
//! held `declare`.

use super::super::parse_class_member_field::FieldMarker;
use super::Parser;
use crate::ast::PropKey;
use crate::lexer::Token;

impl<'a> Parser<'a> {
    /// Consume a `readonly` or `declare` modifier at the cursor, setting
    /// `is_readonly` or [`Parser::class_member_declare`]. Either word is
    /// the member's own name instead (`readonly() {}`, `declare = 1`)
    /// unless a member name follows it, and `declare` also when a line
    /// break does.
    pub(in crate::parser) fn eat_field_modifier(
        &mut self,
        class_name: &str,
        is_readonly: &mut bool,
    ) -> Result<bool, String> {
        let next = self.tokens.get(self.pos + 1).map(|t| &t.token);
        if matches!(self.peek(), Token::Ident(s) if s == "readonly") {
            if !matches!(next, Some(Token::Ident(_))) {
                return Ok(false);
            }
            self.pos += 1;
            *is_readonly = true;
            return Ok(true);
        }
        if !matches!(self.peek(), Token::Ident(s) if s == "declare") {
            return Ok(false);
        }
        // a computed key or a private name follows the modifier as it
        // would any other; `declare` then a `[` or `#x` on its line is
        // no field named `declare`, which would need a `;` or a break
        let names_member = matches!(
            next,
            Some(
                Token::Ident(_)
                    | Token::String(_)
                    | Token::Number(_)
                    | Token::PrivateIdent(_)
                    | Token::LBracket
            )
        ) || next.is_some_and(|t| Parser::keyword_property_name(t).is_some());
        if !names_member || self.has_newline_before(self.pos + 1) {
            return Ok(false);
        }
        // TS18019
        if matches!(next, Some(Token::PrivateIdent(_))) {
            return Err(format!(
                "`declare` modifier cannot be used with a private identifier in class \
                 `{class_name}` at {}",
                self.at()
            ));
        }
        if self.class_member_declare {
            return Err(format!(
                "`declare` modifier already seen in class `{class_name}` at {}",
                self.at()
            ));
        }
        self.pos += 1;
        self.class_member_declare = true;
        Ok(true)
    }

    /// TS1031 — `declare` applies to a field only, never to a method,
    /// accessor or constructor.
    pub(in crate::parser) fn reject_declare_method(&self, class_name: &str) -> Result<(), String> {
        if !self.class_member_declare {
            return Ok(());
        }
        Err(format!(
            "`declare` modifier cannot appear on a method in class `{class_name}` at {}",
            self.at()
        ))
    }

    /// Check a just-parsed `declare` field and record it. `initialized`:
    /// the field parser pushed an initializer for it.
    pub(in crate::parser) fn finish_declare_field(
        &mut self,
        class_name: &str,
        key: PropKey,
        marker: FieldMarker,
        is_static: bool,
        initialized: bool,
    ) -> Result<(), String> {
        let field = key.lossy().into_owned();
        // TS1039 / TS1255 — a declared field is ambient: it has no
        // initializer and nothing to assert definite assignment about
        if initialized {
            return Err(format!(
                "initializers are not allowed on `declare` field `{field}` in class `{class_name}` at {}",
                self.at()
            ));
        }
        if matches!(marker, FieldMarker::Definite) {
            return Err(format!(
                "a definite assignment assertion `!` is not permitted on `declare` field `{field}` in class `{class_name}` at {}",
                self.at()
            ));
        }
        if is_static {
            panic!("`static declare` field `{field}` in class `{class_name}` — not yet supported");
        }
        let decl = (self.current_class_decl_id, key);
        self.ast.field_modifiers.declared.insert(decl);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::lexer::tokenize;
    use crate::parser::parse;

    fn parse_src(src: &str) -> Result<crate::ast::Ast, String> {
        let tokens = tokenize(src).expect("lex");
        parse(src, &tokens)
    }

    fn desugar(src: &str) {
        let mut ast = parse_src(src).expect("parse");
        crate::ast::desugar_classes(&mut ast);
        // a refusal fails the test as the panics around it do
        if let Some(e) = ast.class_errors.first() {
            panic!("{e}");
        }
    }

    const BASE: &str = "class B { x: number | string = 5; y: number = 1; }\n";

    #[test]
    fn a_declared_field_is_recorded_without_an_initializer() {
        let ast =
            parse_src(&format!("{BASE}class D extends B {{ declare x: number; }}")).expect("parse");
        assert!(
            (ast.field_modifiers.declared.iter()).any(|(_, f)| f.lossy() == "x"),
            "{:?}",
            ast.field_modifiers.declared
        );
    }

    #[test]
    fn declare_is_a_member_name_unless_a_name_follows_on_its_line() {
        for src in [
            "class C { declare() { return 1; } }",
            "class C { declare = 1; }",
            "class C { declare: number = 2; }",
            "class C { declare\n x = 1; }",
        ] {
            let ast = parse_src(src).unwrap_or_else(|e| panic!("{src}: {e}"));
            assert!(ast.field_modifiers.declared.is_empty(), "{src}");
        }
    }

    #[test]
    fn a_declared_field_takes_no_initializer_and_no_method_takes_declare() {
        for src in [
            "class C { declare x: number = 1; }",
            "class C { declare x!: number; }",
            "class C { declare m() {} }",
            "class C { declare *g() {} }",
            "class C { declare get v() { return 1; } }",
            "class C { declare declare x: number; }",
            "class C extends B { declare #x: number; }",
        ] {
            assert!(parse_src(src).is_err(), "{src}");
        }
    }

    #[test]
    fn a_nested_class_keeps_its_declare_to_itself() {
        let src = "class A { z = 3; }\nclass C { [(class extends A { declare z: number; }, \"k\")] = 1; }";
        let ast = parse_src(src).expect("parse");
        assert_eq!(ast.field_modifiers.declared.len(), 1);
    }

    #[test]
    fn readonly_is_a_modifier_only_before_a_name() {
        let ast = parse_src("class C { readonly x = 1; readonly() { return 2; } }").expect("parse");
        let names: Vec<_> = (ast.field_modifiers.readonly.iter())
            .map(|(_, f)| f.lossy())
            .collect();
        assert_eq!(names, ["x"]);
    }

    #[test]
    #[should_panic(expected = "a computed `declare` field")]
    fn a_computed_declared_field_is_not_supported_yet() {
        desugar(&format!(
            "const k = \"x\";\n{BASE}class D extends B {{ declare [k]: number; }}"
        ));
    }

    #[test]
    #[should_panic(expected = "no parent class declares")]
    fn a_declared_field_no_parent_declares_is_not_supported_yet() {
        desugar(&format!("{BASE}class D extends B {{ declare z: number; }}"));
    }

    #[test]
    fn a_narrower_declared_type_is_accepted() {
        desugar(&format!(
            "{BASE}class D extends B {{ declare x: number; declare y: number; }}"
        ));
        desugar("class O { x?: number; }\nclass P extends O { declare x: number; }\n");
    }

    #[test]
    #[should_panic(expected = "TS2416")]
    fn a_declared_type_outside_the_parent_type_is_ts2416() {
        desugar(&format!("{BASE}class D extends B {{ declare y: string; }}"));
    }
}
