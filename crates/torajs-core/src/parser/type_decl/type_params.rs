//! The one type-parameter list grammar every declaration form shares:
//! `<const in out T extends C = D, ...>` on functions, methods, arrows,
//! classes, interfaces and `type` aliases.

use super::super::*;
use crate::ast::TypeParamDecl;

impl<'a> Parser<'a> {
    /// The optional `<...>` list at `self.pos`; no `<` answers none.
    pub(in crate::parser) fn parse_type_param_list(
        &mut self,
    ) -> Result<Vec<TypeParamDecl>, String> {
        if !matches!(self.peek(), Token::Lt) {
            return Ok(Vec::new());
        }
        self.pos += 1;
        self.parse_type_param_items()
    }

    /// The entries after the `<`, through the closing `>`. A trailing
    /// comma is allowed; an entry's modifiers, constraint and default
    /// are kept as written, the last two widened to their base types.
    pub(in crate::parser) fn parse_type_param_items(
        &mut self,
    ) -> Result<Vec<TypeParamDecl>, String> {
        let mut out = Vec::new();
        loop {
            let (is_const, is_in, is_out) = self.parse_type_param_modifiers();
            let Token::Ident(name) = self.peek() else {
                break;
            };
            let name = name.clone();
            self.pos += 1;
            let constraint = self.type_param_ann_after(Token::Extends)?;
            let default = self.type_param_ann_after(Token::Eq)?;
            out.push(TypeParamDecl {
                name,
                constraint,
                default,
                is_const,
                is_in,
                is_out,
            });
            if !matches!(self.peek(), Token::Comma) {
                break;
            }
            self.pos += 1;
        }
        self.consume_type_close("type parameters")?;
        Ok(out)
    }

    /// The annotation after `t` (`extends` / `=`), when `t` is next.
    fn type_param_ann_after(&mut self, t: Token) -> Result<Option<String>, String> {
        if *self.peek() != t {
            return Ok(None);
        }
        self.pos += 1;
        let ann = self.parse_type_ann()?;
        Ok(Some(crate::ast::type_ann::literal::widen_literal_types(
            &ann,
        )))
    }

    /// `const`, `in` and `out` before a parameter name. `in` and `out`
    /// are modifiers only when a name follows (`<out>` names `out`).
    fn parse_type_param_modifiers(&mut self) -> (bool, bool, bool) {
        let (mut is_const, mut is_in, mut is_out) = (false, false, false);
        loop {
            let next_is_name = matches!(
                self.tokens.get(self.pos + 1).map(|t| &t.token),
                Some(Token::Ident(_) | Token::Const)
            );
            match self.peek() {
                Token::Const => is_const = true,
                Token::Ident(m) if m == "in" && next_is_name => is_in = true,
                Token::Ident(m) if m == "out" && next_is_name => is_out = true,
                _ => return (is_const, is_in, is_out),
            }
            self.pos += 1;
        }
    }

    /// A `type` or `interface` declaration's list, recorded by the
    /// declared name when it has one; answers the names.
    pub(in crate::parser) fn parse_decl_type_params(
        &mut self,
        decl: &str,
    ) -> Result<Vec<String>, String> {
        let params = self.parse_type_param_list()?;
        let names = params.iter().map(|p| p.name.clone()).collect();
        if params.is_empty() {
            return Ok(names);
        }
        // a second generic declaration of the name (another scope, a
        // merged module) makes the record ambiguous: none is kept
        match self.ast.decl_type_params.types.get_mut(decl) {
            Some(slot) => *slot = None,
            None => {
                self.ast
                    .decl_type_params
                    .types
                    .insert(decl.to_string(), Some(params));
            }
        }
        Ok(names)
    }

    /// A class declaration's `decl_id`, with its type-parameter list
    /// and the heritage arguments its header just parsed recorded
    /// under it; the arguments under its name as well.
    pub(in crate::parser) fn mint_class_decl(
        &mut self,
        name: &str,
        params: &[TypeParamDecl],
    ) -> u32 {
        let id = self.ast.mint_class_decl_id();
        let tables = &mut self.ast.decl_type_params;
        if !params.is_empty() {
            tables.classes.insert(id, params.to_vec());
        }
        if let Some(args) = tables.pending_heritage.take() {
            tables.heritage.insert(id, args.clone());
            self.ast
                .class_parent_type_args
                .insert(name.to_string(), args);
        }
        id
    }
}
