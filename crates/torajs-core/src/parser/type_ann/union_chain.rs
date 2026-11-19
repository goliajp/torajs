//! The parser side of union type annotations — `A | B | ...` (TS §3.4
//! union types); the canonical spelling is `ast::type_ann::union`.

use super::*;
use crate::ast::type_ann::union::union_combine;

impl Parser<'_> {
    /// A trailing `| member` chain after an already-read member.
    ///
    /// The rest of the chain is read as one annotation and combined,
    /// which flattens it: the combine step takes nested markers apart
    /// again. The rest is read through the unrecorded inner reader so
    /// the arrow-return context (`type_ann_depth`) of the whole union
    /// is the one its first member saw.
    pub(super) fn consume_union_suffix(&mut self, first: String) -> Result<String, String> {
        if !matches!(self.peek(), Token::Pipe) {
            return Ok(first);
        }
        self.pos += 1;
        let rest = self.parse_type_ann_inner()?;
        Ok(union_combine(&[first.as_str(), rest.as_str()]))
    }

    /// Whether the `{` at the cursor opens an object type that is only
    /// part of a longer type: the first member of a union (`{ .. } |
    /// ..`, `{ .. }[] | ..`) or the element of an array type (`{ ..
    /// }[]`), so a type alias must read its right side as one
    /// annotation.
    pub(in crate::parser) fn brace_type_is_operand(&self) -> bool {
        let mut depth = 0usize;
        let mut i = self.pos;
        while let Some(t) = self.tokens.get(i) {
            match t.token {
                Token::LBrace => depth += 1,
                Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        i += 1;
        let body_end = i;
        while matches!(self.tokens.get(i).map(|t| &t.token), Some(Token::LBracket))
            && matches!(
                self.tokens.get(i + 1).map(|t| &t.token),
                Some(Token::RBracket)
            )
        {
            i += 2;
        }
        i > body_end || matches!(self.tokens.get(i).map(|t| &t.token), Some(Token::Pipe))
    }
}
