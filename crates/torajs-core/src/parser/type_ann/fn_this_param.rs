//! The TS this-parameter of a function type, `(this: T, ...) => R`.

use super::*;

impl Parser<'_> {
    /// Consume a leading this-parameter of a function type's parameter
    /// list (the cursor just past `(`), answering whether there was one.
    /// It types the callee's `this` and adds no parameter, as on the value
    /// side. Only `this:` is one, since a bare `(this)` is the grouped
    /// polymorphic this type; either way out leaves the cursor on the next
    /// parameter or on `)`.
    pub(crate) fn consume_fn_type_this_param(&mut self) -> Result<bool, String> {
        let next = self.tokens.get(self.pos + 1).map(|s| &s.token);
        if !matches!(self.peek(), Token::This) || !matches!(next, Some(Token::Colon)) {
            return Ok(false);
        }
        self.try_consume_this_param(true)?;
        Ok(true)
    }
}
