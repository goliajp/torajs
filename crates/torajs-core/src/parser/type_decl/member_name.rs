//! The name of a member of an object type body (TS §3.9.2
//! PropertyName): an identifier, a string literal, a numeric literal
//! (named by its ToString, so `1`, `1.0` and `"1"` are one member), or
//! a computed name written as a string or numeric literal (`["a"]`).

use super::super::*;
use crate::ast::PropKey;

impl Parser<'_> {
    /// The member name at the cursor, consumed; `None` (nothing
    /// consumed) when the cursor is not at one.
    pub(in crate::parser) fn type_member_name(&mut self) -> Option<PropKey> {
        let tok = |p: &Self, i: usize| p.tokens.get(p.pos + i).map(|t| &t.token);
        let (key, len) = match tok(self, 0)? {
            Token::Ident(n) => (PropKey::from(n.as_str()), 1),
            // a reserved word is an IdentifierName here (§13.2.5); `new (`
            // opens a construct signature instead
            t if Self::keyword_property_name(t).is_some()
                && !opens_construct_sig(tok(self, 0), tok(self, 1)) =>
            {
                (PropKey::from(Self::keyword_property_name(t)?), 1)
            }
            Token::LBracket if matches!(tok(self, 2), Some(Token::RBracket)) => {
                (literal_key(tok(self, 1)?)?, 3)
            }
            t => (literal_key(t)?, 1),
        };
        self.pos += len;
        Some(key)
    }

    /// Whether a member name starts at token `i` from the cursor (the
    /// lookahead past a `readonly` modifier).
    pub(in crate::parser) fn at_type_member_name(&self, i: usize) -> bool {
        let tok = |j: usize| self.tokens.get(self.pos + j).map(|t| &t.token);
        match tok(i) {
            Some(Token::Ident(_) | Token::String(_) | Token::Number(_) | Token::LBracket) => true,
            Some(t) => {
                Self::keyword_property_name(t).is_some() && !opens_construct_sig(tok(i), tok(i + 1))
            }
            None => false,
        }
    }
}

fn opens_construct_sig(t: Option<&Token>, next: Option<&Token>) -> bool {
    matches!(t, Some(Token::New)) && matches!(next, Some(Token::LParen | Token::Lt))
}

fn literal_key(t: &Token) -> Option<PropKey> {
    match t {
        Token::String(s) => Some(PropKey::from(s.clone())),
        Token::Number(n) => Some(crate::ast::number_prop_key(*n)),
        _ => None,
    }
}
