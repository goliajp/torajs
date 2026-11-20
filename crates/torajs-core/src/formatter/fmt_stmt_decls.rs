//! `Formatter::fmt_{fn,type,class}_decl` — helpers
//! invoked from the top-level `fmt_stmt` dispatcher (in
//! `formatter/fmt_stmt.rs`) for every `Stmt` variant whose body
//! exceeded ~30 LOC inline. Per Rust's multi-impl-blocks pattern,
//! all three live in their own `impl Formatter` block here so the
//! dispatcher file stays at one variant ≈ one line.
//!
//! Extracted from `fmt_stmt.rs` (2026-05-25, god-file decomp batch 19).

use crate::ast::type_ann::alias;
use crate::ast::{ClassCtor, ClassMethod, ExprId, Param, PropKey, StaticInit, Stmt, SwitchCase};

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
            self.write_ann(ret, || format!("return type of `{name}`"));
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
        if let Some(ann) = alias::alias_target(fields) {
            self.write(" = ");
            self.write_ann(ann, || format!("target of type alias `{name}`"));
            return;
        }
        self.write(" = { ");
        for (i, (fn_, fty)) in fields.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            let field = fn_.to_string_lossy_owned();
            self.write(&field);
            self.write(": ");
            self.write_ann(fty, || format!("type of field `{field}` of `{name}`"));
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
            self.fmt_prec(p, super::prec::CALL);
        }
        self.write(" {");
        self.newline();
        self.indent += 1;
        for (fn_, ann) in fields {
            self.write_indent();
            let field = fn_.to_string_lossy_owned();
            self.write(&field);
            self.write(": ");
            self.write_ann(ann, || format!("type of field `{field}` of `{name}`"));
            self.newline();
        }
        for si in static_init {
            self.write_indent();
            match si {
                StaticInit::Field(sf) => {
                    self.write("static ");
                    let field = sf.name.to_string_lossy_owned();
                    self.write(&field);
                    self.write(": ");
                    self.write_ann(&sf.type_ann, || {
                        format!("type of static field `{field}` of `{name}`")
                    });
                    self.write(" = ");
                    self.fmt_prec(sf.init, super::prec::ASSIGN);
                    self.newline();
                }
                StaticInit::Block(stmts) => {
                    self.write("static {");
                    self.newline();
                    self.indent += 1;
                    for s in stmts {
                        self.fmt_stmt(s);
                        self.newline();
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
