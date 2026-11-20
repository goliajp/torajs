//! `Formatter::fmt_module_decl` — §16.2 `import` / `export`
//! declarations, invoked from the `fmt_stmt` dispatcher.

use crate::ast::{ExportStar, ExprId, Stmt};
use crate::parser::type_ann_helpers::is_identifier_name;
use torajs_wtf8::Wtf8Buf;

use super::Formatter;

impl<'a> Formatter<'a> {
    /// `{ type A, b as c }` — the `type`-modified specifiers first;
    /// the source order between the two kinds is not kept.
    fn fmt_specifiers(
        &mut self,
        named: &[(String, Option<String>)],
        type_named: &[(String, Option<String>)],
    ) {
        self.write("{ ");
        let typed = type_named.iter().map(|s| (true, s));
        for (i, (typed, (n, alias))) in typed.chain(named.iter().map(|s| (false, s))).enumerate() {
            if i > 0 {
                self.write(", ");
            }
            if typed {
                self.write("type ");
            }
            self.write(n);
            if let Some(a) = alias {
                self.write(" as ");
                self.write(a);
            }
        }
        self.write(" }");
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fmt_import_decl(
        &mut self,
        default: Option<&str>,
        namespace: Option<&str>,
        named: &[(String, Option<String>)],
        source: &str,
        type_only: bool,
        type_named: &[(String, Option<String>)],
        deferred: bool,
    ) {
        self.write_indent();
        self.write(if type_only { "import type " } else { "import " });
        let mut wrote_clause = false;
        if let Some(d) = default {
            self.write(d);
            wrote_clause = true;
        }
        if let Some(ns) = namespace {
            if wrote_clause {
                self.write(", ");
            }
            self.write(if deferred { "defer * as " } else { "* as " });
            self.write(ns);
            wrote_clause = true;
        }
        if !named.is_empty() || !type_named.is_empty() {
            if wrote_clause {
                self.write(", ");
            }
            self.fmt_specifiers(named, type_named);
            wrote_clause = true;
        }
        if wrote_clause {
            self.write(" from ");
        }
        self.write("'");
        self.write(source);
        self.write("'");
    }

    /// §16.2 module syntax — `import` / `export` declarations. Taking
    /// the node whole is what keeps the `fmt_stmt` dispatch arm a
    /// single line: between them the two variants carry nine fields,
    /// and spelling those out at the call site is what pushed that
    /// function past the 200-line limit.
    pub(super) fn fmt_module_decl(&mut self, s: &Stmt) {
        match s {
            Stmt::ImportDecl {
                default,
                namespace,
                named,
                source,
                type_only,
                type_named,
                deferred,
                attributes,
            } => {
                self.fmt_import_decl(
                    default.as_deref(),
                    namespace.as_deref(),
                    named,
                    source,
                    *type_only,
                    type_named,
                    *deferred,
                );
                self.fmt_with_clause(attributes);
            }
            Stmt::ExportDecl {
                inner,
                named,
                default_expr,
                source,
                star,
                type_only,
                type_named,
                attributes,
            } => {
                self.fmt_export_decl(
                    inner.as_deref(),
                    named,
                    *default_expr,
                    source.as_deref(),
                    star.as_ref(),
                    *type_only,
                    type_named,
                );
                self.fmt_with_clause(attributes);
            }
            _ => {}
        }
    }

    /// ` with { type: "json" }` after a module source; nothing when
    /// the declaration carries no attribute.
    fn fmt_with_clause(&mut self, attributes: &[(String, String)]) {
        if attributes.is_empty() {
            return;
        }
        self.write(" with { ");
        for (i, (key, value)) in attributes.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            if is_identifier_name(key) {
                self.write(key);
            } else {
                self.fmt_string_lit(&Wtf8Buf::from(key.as_str()));
            }
            self.write(": ");
            self.fmt_string_lit(&Wtf8Buf::from(value.as_str()));
        }
        self.write(" }");
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fmt_export_decl(
        &mut self,
        inner: Option<&Stmt>,
        named: &[(String, Option<String>)],
        default_expr: Option<ExprId>,
        source: Option<&str>,
        star: Option<&ExportStar>,
        type_only: bool,
        type_named: &[(String, Option<String>)],
    ) {
        self.write_indent();
        self.write(if type_only { "export type " } else { "export " });
        if let Some(eid) = default_expr {
            self.write("default ");
            self.fmt_prec(eid, super::prec::ASSIGN);
            return;
        }
        if let Some(star) = star {
            self.write("*");
            if let ExportStar::AsNamespace(ns) = star {
                self.write(" as ");
                self.write(ns);
            }
            if let Some(src) = source {
                self.write(" from \"");
                self.write(src);
                self.write("\"");
            }
            return;
        }
        if !named.is_empty() || !type_named.is_empty() || source.is_some() {
            self.fmt_specifiers(named, type_named);
            if let Some(src) = source {
                self.write(" from \"");
                self.write(src);
                self.write("\"");
            }
            return;
        }
        if let Some(s) = inner {
            // Inner stmt already emits its own indent — strip by
            // temporarily clearing indent for the recursive call.
            let saved = self.indent;
            self.indent = 0;
            self.fmt_stmt(s);
            self.indent = saved;
        }
    }
}
