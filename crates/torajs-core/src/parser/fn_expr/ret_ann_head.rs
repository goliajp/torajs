//! The leading name of an arrow's return annotation, as the arrow
//! lookahead scans it: an identifier, `void`, or a type query
//! `typeof a.b` (`(a: T): typeof x => …` is an arrow head).

use super::*;

impl Parser<'_> {
    /// The index past the name starting at `j`; `None` when no name
    /// starts there.
    pub(super) fn skip_ret_ann_name(&self, j: usize) -> Option<usize> {
        let tok = |k: usize| self.tokens.get(k).map(|s| &s.token);
        match tok(j)? {
            Token::Ident(_) | Token::Void => Some(j + 1),
            Token::TypeOf if matches!(tok(j + 1), Some(Token::Ident(_) | Token::This)) => {
                let mut k = j + 2;
                while matches!(tok(k), Some(Token::Dot))
                    && matches!(tok(k + 1), Some(Token::Ident(_)))
                {
                    k += 2;
                }
                Some(k)
            }
            _ => None,
        }
    }
}
