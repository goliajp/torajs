//! JSX elements, printed back with their text and attribute strings
//! as written.

use crate::ast::{JsxAttr, JsxAttrValue, JsxChild, JsxElement};

use super::Formatter;

impl Formatter<'_> {
    pub(super) fn fmt_jsx(&mut self, el: &JsxElement) {
        let name = el
            .name
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        self.write("<");
        self.write(&name);
        for a in &el.attrs {
            self.write(" ");
            match a {
                JsxAttr::Spread(e) => {
                    self.write("{...");
                    self.fmt_expr(*e);
                    self.write("}");
                }
                JsxAttr::Named { ns, name, value } => {
                    if let Some(ns) = ns {
                        self.write(ns);
                        self.write(":");
                    }
                    self.write(name);
                    match value {
                        None => {}
                        Some(JsxAttrValue::Str(s)) => {
                            // JSX strings have no escapes: keep a quote the
                            // text does not contain
                            let q = if s.raw.contains('"') { "'" } else { "\"" };
                            self.write("=");
                            self.write(q);
                            self.write(&s.raw);
                            self.write(q);
                        }
                        Some(JsxAttrValue::Container(e)) => {
                            self.write("={");
                            self.fmt_expr(*e);
                            self.write("}");
                        }
                        Some(JsxAttrValue::Element(e)) => {
                            self.write("=");
                            self.fmt_expr(*e);
                        }
                    }
                }
            }
        }
        if el.self_closing {
            self.write(" />");
            return;
        }
        self.write(">");
        for c in &el.children {
            match c {
                JsxChild::Text(s) => self.write(&s.raw),
                JsxChild::Container(e) => {
                    self.write("{");
                    if let Some(e) = e {
                        self.fmt_expr(*e);
                    }
                    self.write("}");
                }
                JsxChild::Spread(e) => {
                    self.write("{...");
                    self.fmt_expr(*e);
                    self.write("}");
                }
                JsxChild::Element(e) => self.fmt_expr(*e),
            }
        }
        self.write("</");
        self.write(&name);
        self.write(">");
    }
}
