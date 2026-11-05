use super::super::Parser;
use crate::ast::{Expr, ExprId, PropKey};

impl Parser<'_> {
    /// §15.7.10 ClassFieldDefinitionEvaluation — a field's initializer
    /// is a NamedEvaluation with the field's name: `x = function () {}`
    /// names the function "x", and a Private Name gives its
    /// description, so `#x = () => 1` names it "#x" (`name` of the key
    /// `__priv_<class>__x`). An anonymous class takes it here; a
    /// function is named by the lowering, which reads
    /// `Ast::field_init_names` back after the class has desugared into
    /// `__sf_<C>__<k>` slots and constructor stores whose own names are
    /// tr's, not the user's.
    pub(in crate::parser) fn name_field_init(&mut self, class: &str, key: &PropKey, init: ExprId) {
        let Some(k) = key.as_str() else {
            return;
        };
        let display = match k.strip_prefix(&format!("__priv_{class}__")) {
            Some(raw) => format!("#{raw}"),
            None => k.to_string(),
        };
        self.name_anonymous_class_expr(&display, init);
        self.ast.field_init_names.insert(init, display);
    }

    /// §13.15.2 — `D = class {}`, `D &&= class {}`, `D ||= …` and
    /// `D ??= …` name an anonymous class "D" when the target is an
    /// IdentifierRef; a member / index target names nothing. A
    /// function on the right is named later off the same Assign node
    /// (`ast::named_eval`), after lifting has replaced it. A
    /// parenthesized `(D)` is not an IdentifierRef and names nothing.
    pub(in crate::parser) fn name_assign_value(&mut self, assign: ExprId, paren_target: bool) {
        let Expr::Assign { target, value } = self.ast.get_expr(assign) else {
            return;
        };
        let Expr::Ident(n) = self.ast.get_expr(*target) else {
            return;
        };
        let (n, value) = (n.clone(), *value);
        if paren_target {
            self.ast.paren_target_values.insert(value);
            return;
        }
        self.name_anonymous_class_expr(&n, value);
    }

    /// ES §8.4 NamedEvaluation — an anonymous class expression takes
    /// the name of the binding it is assigned to. The parser has
    /// already replaced the expression with its `__ClassExpr_<id>`
    /// synth Ident, so a naming position records the user spelling
    /// against that synth and `class_display_name` reads it back for
    /// `.name`, the class-object print and the instance prefix.
    /// First naming wins — a later alias of the same class does not
    /// rename it. A class expression with its OWN BindingIdentifier
    /// (`class Named {}`) never reaches here: the parser keeps that
    /// name, and there is no synth to override.
    pub(in crate::parser) fn name_anonymous_class_expr(&mut self, name: &str, value: ExprId) {
        // A nested class's static-initializer class expression is
        // evaluated through an arrow the parser minted for it
        // (`class_expr_iife`); the class is still the initializer.
        let synth = match self.ast.class_expr_iife_calls.get(&value) {
            Some(s) => s.clone(),
            None => match self.ast.get_expr(value) {
                Expr::Ident(s) => s.clone(),
                _ => return,
            },
        };
        if !synth.starts_with("__ClassExpr_") {
            return;
        }
        self.ast
            .class_expr_display_names
            .entry(synth)
            .or_insert_with(|| name.to_string());
    }
}
