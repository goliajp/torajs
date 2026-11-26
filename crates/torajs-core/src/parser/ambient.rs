//! The declaration-file dialect ([`Dialect::Dts`]): `declare` is a
//! modifier the declaration behind it drops, and a function or a
//! variable declared without a body or an initializer is an
//! [`Stmt::AmbientDecl`] holding its declared type. In a TypeScript
//! source the same modifier erases the declaration (`erased`).

use super::*;
use crate::ast::type_ann::{kw, marker};

mod erased;

impl Parser<'_> {
    /// `declare <declaration>` in a declaration file: the declaration,
    /// the modifier dropped. `declare enum` is the enum parser's own
    /// head; `declare module`, `declare global` and `declare namespace`
    /// declare nothing this reader carries yet and are refused.
    pub(super) fn try_parse_ambient_head(&mut self) -> Option<Result<Stmt, String>> {
        if !matches!(self.peek(), Token::Ident(w) if w == "declare")
            || self.has_newline_before(self.pos + 1)
        {
            return None;
        }
        if self.dialect != Dialect::Dts {
            return self.try_erase_declare();
        }
        let next = |p: &Self, i: usize| p.tokens.get(p.pos + i).map(|t| &t.token);
        match next(self, 1) {
            Some(Token::Ident(w)) if w == "enum" => return None,
            Some(Token::Const) if matches!(next(self, 2), Some(Token::Ident(w)) if w == "enum") => {
                return None;
            }
            Some(Token::Ident(w)) if matches!(w.as_str(), "module" | "global" | "namespace") => {
                return Some(Err(format!(
                    "`declare {w}` in a declaration file is not supported yet at {}",
                    self.at()
                )));
            }
            _ => {}
        }
        self.pos += 1;
        Some(self.parse_stmt_dispatch())
    }

    /// A function declaration that ends after its signature: an overload
    /// signature in TypeScript, which declares nothing apart from the
    /// implementation that follows (an empty block stands in for it),
    /// and in a declaration file the declaration itself, which also ends
    /// where a line does. `None` when a body follows.
    pub(super) fn fn_signature_only(
        &mut self,
        name: &str,
        type_params: &[String],
        params: &[Param],
        ret: Option<&str>,
    ) -> Option<Stmt> {
        let dts = self.dialect == Dialect::Dts;
        let semi = matches!(self.peek(), Token::Semi);
        let line_ends = dts
            && !matches!(self.peek(), Token::LBrace)
            && (self.has_newline_before(self.pos)
                || matches!(self.peek(), Token::RBrace | Token::Eof));
        if !semi && !line_ends {
            return None;
        }
        if semi {
            self.pos += 1;
        }
        if !dts {
            return Some(Stmt::Block(Vec::new()));
        }
        Some(Stmt::AmbientDecl {
            name: name.to_string(),
            type_ann: type_params.is_empty().then(|| fn_face(params, ret)),
        })
    }
}

/// The function-type annotation of a signature: an untyped parameter
/// and an omitted return type are `any`, as TypeScript reads them in a
/// declaration file.
fn fn_face(params: &[Param], ret: Option<&str>) -> String {
    let params: Vec<String> = params
        .iter()
        .map(|p| {
            let ty = p.type_ann.as_deref().unwrap_or(kw::ANY);
            if p.is_rest {
                marker::rest(ty)
            } else {
                ty.to_string()
            }
        })
        .collect();
    crate::ast::type_ann::fnsig::fn_type_ann("__fn", &params.join("|"), ret.unwrap_or(kw::ANY))
}
