//! JSX elements and fragments in a `.tsx` / `.jsx` file, read off the
//! tokens the lexer cuts inside elements (`JsxIdent`, `JsxText`,
//! `JsxString`, `LtSlash`); a `{}` container holds ordinary tokens.

use super::*;
use crate::ast::{JsxAttr, JsxAttrValue, JsxChild, JsxElement, JsxName, JsxStr, decode_jsx};

impl Parser<'_> {
    /// A primary expression, or in a `.tsx` / `.jsx` file the JSX
    /// element a `<` there opens.
    pub(super) fn parse_primary_or_jsx(&mut self) -> Result<ExprId, String> {
        if self.dialect == Dialect::Tsx && matches!(self.peek(), Token::Lt) {
            let start = self.pos;
            self.pos += 1;
            return self.parse_jsx_element(start);
        }
        self.parse_primary()
    }

    /// The element or fragment whose `<` is at `start`, `self.pos`
    /// past it.
    pub(super) fn parse_jsx_element(&mut self, start: usize) -> Result<ExprId, String> {
        let lt_at = self.tokens[start].span.start;
        let this = self.this_expr();
        let el = if matches!(self.peek(), Token::Gt) {
            self.pos += 1;
            let children = self.parse_jsx_children(lt_at)?;
            if !matches!(self.peek(), Token::Gt) {
                return Err(format!(
                    "expected `</>` at {} closing the JSX fragment opened at {lt_at}",
                    self.at()
                ));
            }
            self.pos += 1;
            JsxElement {
                name: None,
                attrs: Vec::new(),
                children,
                self_closing: false,
                this,
            }
        } else {
            let name = self.parse_jsx_name()?;
            let attrs = self.parse_jsx_attrs()?;
            let self_closing = matches!(self.peek(), Token::Slash);
            if self_closing {
                self.pos += 1;
            }
            if !matches!(self.peek(), Token::Gt) {
                return Err(format!("expected `>` in the JSX tag at {}", self.at()));
            }
            self.pos += 1;
            let mut children = Vec::new();
            if !self_closing {
                children = self.parse_jsx_children(lt_at)?;
                let close_at = self.at();
                let closing = match self.peek() {
                    Token::Gt => None,
                    _ => Some(self.parse_jsx_name()?),
                };
                if closing.as_ref() != Some(&name) || !matches!(self.peek(), Token::Gt) {
                    return Err(format!(
                        "expected the closing tag at {close_at} to be `</{}>`, matching the \
                         JSX element opened at {lt_at}",
                        name
                    ));
                }
                self.pos += 1;
            }
            JsxElement {
                name: Some(name),
                attrs,
                children,
                self_closing,
                this,
            }
        };
        self.ast.jsx_at = Some(self.ast.jsx_at.map_or(lt_at, |a| a.min(lt_at)));
        Ok(self.add_expr_at(start, Expr::Jsx(Box::new(el))))
    }

    /// `a`, `a:b` or `a.b.c`.
    fn parse_jsx_name(&mut self) -> Result<JsxName, String> {
        let first = self.jsx_ident("an element name")?;
        if matches!(self.peek(), Token::Colon) {
            self.pos += 1;
            let name = self.jsx_ident("a name after `:`")?;
            return Ok(JsxName::Namespaced { ns: first, name });
        }
        if !matches!(self.peek(), Token::Dot) {
            return Ok(JsxName::Ident(first));
        }
        let mut parts = vec![first];
        while matches!(self.peek(), Token::Dot) {
            self.pos += 1;
            parts.push(self.jsx_ident("a property name after `.`")?);
        }
        Ok(JsxName::Member(parts))
    }

    fn jsx_ident(&mut self, what: &str) -> Result<String, String> {
        match self.peek() {
            Token::JsxIdent(n) => {
                let n = n.clone();
                self.pos += 1;
                Ok(n)
            }
            t => Err(format!(
                "expected {what} in a JSX tag at {}, got {t:?}",
                self.at()
            )),
        }
    }

    /// Attributes up to the tag's `/` or `>`.
    fn parse_jsx_attrs(&mut self) -> Result<Vec<JsxAttr>, String> {
        let mut attrs = Vec::new();
        loop {
            match self.peek() {
                Token::LBrace => {
                    let at = self.at();
                    self.pos += 1;
                    if !matches!(self.peek(), Token::DotDotDot) {
                        return Err(format!(
                            "expected `...` at {at}: a `{{}}` in a JSX tag spreads attributes"
                        ));
                    }
                    self.pos += 1;
                    let e = self.parse_assign()?;
                    self.expect_jsx_rbrace()?;
                    attrs.push(JsxAttr::Spread(e));
                }
                Token::JsxIdent(_) => {
                    let first = self.jsx_ident("an attribute name")?;
                    let (ns, name) = if matches!(self.peek(), Token::Colon) {
                        self.pos += 1;
                        (Some(first), self.jsx_ident("a name after `:`")?)
                    } else {
                        (None, first)
                    };
                    let value = if matches!(self.peek(), Token::Eq) {
                        self.pos += 1;
                        Some(self.parse_jsx_attr_value()?)
                    } else {
                        None
                    };
                    attrs.push(JsxAttr::Named { ns, name, value });
                }
                _ => return Ok(attrs),
            }
        }
    }

    fn parse_jsx_attr_value(&mut self) -> Result<JsxAttrValue, String> {
        let at = self.at();
        match self.peek() {
            Token::JsxString(raw) => {
                let raw = raw.clone();
                self.pos += 1;
                Ok(JsxAttrValue::Str(JsxStr {
                    value: decode_jsx(&raw, false),
                    raw,
                }))
            }
            Token::LBrace => {
                self.pos += 1;
                if matches!(self.peek(), Token::RBrace) {
                    return Err(format!(
                        "JSX attribute value at {at} must be a non-empty expression"
                    ));
                }
                let e = self.parse_expr()?;
                self.expect_jsx_rbrace()?;
                Ok(JsxAttrValue::Container(e))
            }
            Token::Lt => {
                let start = self.pos;
                self.pos += 1;
                Ok(JsxAttrValue::Element(self.parse_jsx_element(start)?))
            }
            t => Err(format!(
                "expected a JSX attribute value at {at} (a string, `{{expr}}` or an element), \
                 got {t:?}"
            )),
        }
    }

    /// Children up to and past the `</` of the closing tag.
    fn parse_jsx_children(&mut self, lt_at: u32) -> Result<Vec<JsxChild>, String> {
        let mut children = Vec::new();
        loop {
            let at = self.at();
            match self.peek() {
                Token::JsxText(raw) => {
                    if let Some(k) = raw.find(['>', '}']) {
                        let c = &raw[k..k + 1];
                        return Err(format!(
                            "unexpected `{c}` in JSX text at {}: write `{{'{c}'}}`",
                            at + k as u32
                        ));
                    }
                    let raw = raw.clone();
                    self.pos += 1;
                    children.push(JsxChild::Text(JsxStr {
                        value: decode_jsx(&raw, true),
                        raw,
                    }));
                }
                Token::LBrace => {
                    self.pos += 1;
                    let child = match self.peek() {
                        Token::RBrace => JsxChild::Container(None),
                        Token::DotDotDot => {
                            self.pos += 1;
                            JsxChild::Spread(self.parse_assign()?)
                        }
                        _ => JsxChild::Container(Some(self.parse_expr()?)),
                    };
                    self.expect_jsx_rbrace()?;
                    children.push(child);
                }
                Token::Lt => {
                    let start = self.pos;
                    self.pos += 1;
                    children.push(JsxChild::Element(self.parse_jsx_element(start)?));
                }
                Token::LtSlash => {
                    self.pos += 1;
                    return Ok(children);
                }
                _ => {
                    return Err(format!(
                        "unterminated JSX contents: the element opened at {lt_at} has no \
                         closing tag"
                    ));
                }
            }
        }
    }

    fn expect_jsx_rbrace(&mut self) -> Result<(), String> {
        if !matches!(self.peek(), Token::RBrace) {
            return Err(format!(
                "expected `}}` closing the JSX expression container at {}",
                self.at()
            ));
        }
        self.pos += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
