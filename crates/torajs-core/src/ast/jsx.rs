//! JSX element trees (`.tsx` / `.jsx`), shaped after the ESTree JSX
//! extension: an element or fragment, its attributes, and its
//! children. Nested elements, attribute and child expressions are
//! ordinary arena expressions, so an element inside an element is an
//! `Expr::Jsx` of its own.

mod automatic;
mod desugar;
mod entities;
mod pragma;
mod text;

pub use desugar::desugar_jsx;
pub use pragma::{JsxConfig, JsxRuntime, collect_jsx_pragmas};
pub use text::{clean_jsx_text, decode_jsx};

use super::{Ast, ExprId};
use torajs_wtf8::Wtf8Buf;

/// What a desugared JSX call was written as: the element's name
/// (none for a fragment), and whether it named an intrinsic element
/// (passed as a string) rather than a component value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsxOrigin {
    pub name: Option<String>,
    pub intrinsic: bool,
}

/// `<name attrs>children</name>`, `<name attrs />`, or a fragment
/// `<>children</>` (no name, no attributes).
#[derive(PartialEq, Debug, Clone)]
pub struct JsxElement {
    pub name: Option<JsxName>,
    pub attrs: Vec<JsxAttr>,
    pub children: Vec<JsxChild>,
    pub self_closing: bool,
    /// The `this` of the element's position, parsed as a `this` token
    /// there would be; the automatic runtime passes it as `self`. It
    /// is not one of [`Self::child_exprs`]: nothing reads it until the
    /// element is desugared.
    pub this: ExprId,
}

/// An element name: `div`, `svg:rect`, or `a.b.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsxName {
    Ident(String),
    Namespaced {
        ns: String,
        name: String,
    },
    /// `a.b.c`: the object name, then each property in order.
    Member(Vec<String>),
}

impl std::fmt::Display for JsxName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JsxName::Ident(s) => f.write_str(s),
            JsxName::Namespaced { ns, name } => write!(f, "{ns}:{name}"),
            JsxName::Member(parts) => f.write_str(&parts.join(".")),
        }
    }
}

#[derive(PartialEq, Debug, Clone)]
pub enum JsxAttr {
    /// `name`, `name="v"`, `name={e}`, `name=<el/>`; a `ns:name`
    /// spelling keeps the namespace.
    Named {
        ns: Option<String>,
        name: String,
        value: Option<JsxAttrValue>,
    },
    /// `{...e}`
    Spread(ExprId),
}

#[derive(PartialEq, Debug, Clone)]
pub enum JsxAttrValue {
    Str(JsxStr),
    /// `{e}`; an empty container `{}` is a syntax error here
    Container(ExprId),
    /// an element or fragment written as the value
    Element(ExprId),
}

#[derive(PartialEq, Debug, Clone)]
pub enum JsxChild {
    Text(JsxStr),
    /// `{e}`, or an empty container `{}` / `{/* c */}` (`None`)
    Container(Option<ExprId>),
    /// `{...e}`
    Spread(ExprId),
    Element(ExprId),
}

/// JSX text or an attribute string: `value` has its HTML character
/// references decoded, `raw` is the source spelling.
#[derive(PartialEq, Debug, Clone)]
pub struct JsxStr {
    pub value: Wtf8Buf,
    pub raw: String,
}

impl JsxElement {
    /// Every expression the element holds directly: spread and
    /// container expressions, and nested elements, in source order.
    pub fn child_exprs(&self) -> Vec<ExprId> {
        let mut out = Vec::new();
        for a in &self.attrs {
            match a {
                JsxAttr::Spread(e)
                | JsxAttr::Named {
                    value: Some(JsxAttrValue::Container(e) | JsxAttrValue::Element(e)),
                    ..
                } => out.push(*e),
                JsxAttr::Named { .. } => {}
            }
        }
        for c in &self.children {
            match c {
                JsxChild::Container(Some(e)) | JsxChild::Spread(e) | JsxChild::Element(e) => {
                    out.push(*e)
                }
                JsxChild::Text(_) | JsxChild::Container(None) => {}
            }
        }
        out
    }

    /// The element with every expression it holds directly replaced
    /// by `f` of it, visited in [`Self::child_exprs`] order.
    pub fn map_exprs(&self, mut f: impl FnMut(ExprId) -> ExprId) -> JsxElement {
        let attrs = self
            .attrs
            .iter()
            .map(|a| match a {
                JsxAttr::Spread(e) => JsxAttr::Spread(f(*e)),
                JsxAttr::Named { ns, name, value } => JsxAttr::Named {
                    ns: ns.clone(),
                    name: name.clone(),
                    value: value.as_ref().map(|v| match v {
                        JsxAttrValue::Str(s) => JsxAttrValue::Str(s.clone()),
                        JsxAttrValue::Container(e) => JsxAttrValue::Container(f(*e)),
                        JsxAttrValue::Element(e) => JsxAttrValue::Element(f(*e)),
                    }),
                },
            })
            .collect();
        let children = self
            .children
            .iter()
            .map(|c| match c {
                JsxChild::Text(s) => JsxChild::Text(s.clone()),
                JsxChild::Container(e) => JsxChild::Container(e.map(&mut f)),
                JsxChild::Spread(e) => JsxChild::Spread(f(*e)),
                JsxChild::Element(e) => JsxChild::Element(f(*e)),
            })
            .collect();
        JsxElement {
            name: self.name.clone(),
            attrs,
            children,
            self_closing: self.self_closing,
            this: self.this,
        }
    }
}
