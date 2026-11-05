//! Type queries — `typeof x` / `typeof a.b` in a type position (TS
//! §3.8.10): the type of a value binding.
//!
//! The parser has no view of bindings, so the query is spelled into the
//! flat annotation as a marker over the entity name, and the scoped
//! type pass (`ast::scoped_type_decls`) replaces it with the binding's
//! own annotation before anything else reads a type.

use super::*;
use crate::ast::scoped_type_decls::type_query::TYPE_QUERY;

impl Parser<'_> {
    /// Enters on `typeof`; consumes the entity name and its postfix and
    /// answers the marker, `__typeof(a.b)`.
    pub(super) fn parse_type_query(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut path = self.type_query_word()?;
        while matches!(self.peek(), Token::Dot) {
            self.pos += 1;
            path.push('.');
            path.push_str(&self.type_query_word()?);
        }
        self.read_type_postfix(format!("{TYPE_QUERY}{path})"))
    }

    fn type_query_word(&mut self) -> Result<String, String> {
        let w = match self.peek() {
            Token::Ident(n) => n.clone(),
            Token::This => "this".to_string(),
            t => {
                return Err(format!(
                    "expected a name after `typeof` in a type, got {t:?} at {}",
                    self.at()
                ));
            }
        };
        self.pos += 1;
        Ok(w)
    }
}
