//! `Formatter::fmt_{fn,type,class,import,export}_decl` — helpers
//! invoked from the top-level `fmt_stmt` dispatcher (in
//! `formatter/fmt_stmt.rs`) for every `Stmt` variant whose body
//! exceeded ~30 LOC inline. Per Rust's multi-impl-blocks pattern,
//! all five live in their own `impl Formatter` block here so the
//! dispatcher file stays at one variant ≈ one line.
//!
//! Extracted from `fmt_stmt.rs` (2026-05-25, god-file decomp batch 19).

use crate::ast::{
    ClassCtor, ClassMethod, ExportStar, ExprId, Param, PropKey, StaticInit, Stmt, SwitchCase,
};

use super::Formatter;

impl<'a> Formatter<'a> {
    pub(super) fn fmt_fn_decl(
        &mut self,
        name: &str,
        type_params: &[String],
        params: &[Param],
        return_type: Option<&str>,
        body: &[Stmt],
        is_generator: bool,
    ) {
        self.write_indent();
        self.write("function");
        if is_generator {
            self.write("*");
        }
        self.write(" ");
        self.write(name);
        self.fmt_type_params(type_params);
        self.fmt_params(params);
        if let Some(ret) = return_type {
            self.write(": ");
            self.write(ret);
        }
        self.write(" {");
        self.newline();
        self.indent += 1;
        for s in body {
            if self.is_synth_strict_directive(s) {
                continue;
            }
            self.fmt_stmt(s);
            self.newline();
        }
        self.indent -= 1;
        self.write_indent();
        self.write("}");
    }

    pub(super) fn fmt_type_decl(
        &mut self,
        name: &str,
        type_params: &[String],
        fields: &[(PropKey, String)],
    ) {
        self.write_indent();
        self.write("type ");
        self.write(name);
        self.fmt_type_params(type_params);
        self.write(" = { ");
        for (i, (fn_, fty)) in fields.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            self.write(&fn_.to_string_lossy_owned());
            self.write(": ");
            self.write(fty);
        }
        self.write(" }");
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fmt_class_decl(
        &mut self,
        name: &str,
        type_params: &[String],
        parent: Option<ExprId>,
        is_abstract: bool,
        fields: &[(PropKey, String)],
        static_init: &[StaticInit],
        ctor: Option<&ClassCtor>,
        methods: &[ClassMethod],
        static_methods: &[ClassMethod],
    ) {
        self.write_indent();
        if is_abstract {
            self.write("abstract ");
        }
        self.write("class ");
        self.write(name);
        self.fmt_type_params(type_params);
        if let Some(p) = parent {
            self.write(" extends ");
            self.fmt_expr(p);
        }
        self.write(" {");
        self.newline();
        self.indent += 1;
        for (fn_, ann) in fields {
            self.write_indent();
            self.write(&fn_.to_string_lossy_owned());
            self.write(": ");
            self.write(ann);
            self.newline();
        }
        for si in static_init {
            self.write_indent();
            match si {
                StaticInit::Field(sf) => {
                    self.write("static ");
                    self.write(&sf.name.to_string_lossy_owned());
                    self.write(": ");
                    self.write(&sf.type_ann);
                    self.write(" = ");
                    self.fmt_expr(sf.init);
                    self.newline();
                }
                StaticInit::Block(stmts) => {
                    self.write("static {");
                    self.newline();
                    self.indent += 1;
                    for s in stmts {
                        self.fmt_stmt(s);
                    }
                    self.indent -= 1;
                    self.write_indent();
                    self.write("}");
                    self.newline();
                }
            }
        }
        if let Some(ctor) = ctor {
            if !fields.is_empty() || !static_init.is_empty() {
                self.newline();
            }
            self.write_indent();
            self.write("constructor");
            self.fmt_params(&ctor.params);
            self.write(" {");
            self.newline();
            self.indent += 1;
            for s in &ctor.body {
                if self.is_synth_strict_directive(s) {
                    continue;
                }
                self.fmt_stmt(s);
                self.newline();
            }
            self.indent -= 1;
            self.write_indent();
            self.write("}");
            self.newline();
        }
        for m in methods {
            self.newline();
            self.fmt_class_method(m, false);
            self.newline();
        }
        for m in static_methods {
            self.newline();
            self.fmt_class_method(m, true);
            self.newline();
        }
        self.indent -= 1;
        self.write_indent();
        self.write("}");
    }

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
            } => self.fmt_import_decl(
                default.as_deref(),
                namespace.as_deref(),
                named,
                source,
                *type_only,
                type_named,
                *deferred,
            ),
            Stmt::ExportDecl {
                inner,
                named,
                default_expr,
                source,
                star,
                type_only,
                type_named,
            } => self.fmt_export_decl(
                inner.as_deref(),
                named,
                *default_expr,
                source.as_deref(),
                star.as_ref(),
                *type_only,
                type_named,
            ),
            _ => {}
        }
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
            self.fmt_expr(eid);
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
        if !named.is_empty() || !type_named.is_empty() {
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

    pub(super) fn fmt_switch(
        &mut self,
        scrutinee: ExprId,
        cases: &[SwitchCase],
        default: Option<&[Stmt]>,
        default_at: usize,
    ) {
        self.write_indent();
        self.write("switch (");
        self.fmt_expr(scrutinee);
        self.write(") {");
        self.newline();
        self.indent += 1;
        for i in 0..=cases.len() {
            if i == default_at
                && let Some(d) = default
            {
                self.write_indent();
                self.write("default:");
                self.newline();
                self.fmt_clause_body(d);
            }
            if let Some(case) = cases.get(i) {
                self.write_indent();
                self.write("case ");
                self.fmt_expr(case.value);
                self.write(":");
                self.newline();
                self.fmt_clause_body(&case.body);
            }
        }
        self.indent -= 1;
        self.write_indent();
        self.write("}");
    }

    fn fmt_clause_body(&mut self, body: &[Stmt]) {
        self.indent += 1;
        for s in body {
            self.fmt_stmt(s);
            self.newline();
        }
        self.indent -= 1;
    }
}
