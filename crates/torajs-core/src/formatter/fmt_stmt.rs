//! `Formatter::fmt_stmt` — per-Stmt emission walker for `tr fmt`.
//! Each match arm emits source text for one Stmt kind via the
//! surrounding `Formatter`'s write / write_indent / fmt_expr /
//! fmt_stmt (recursive) primitives; the larger arms (If / For /
//! ForOfSplitIter / Try / Switch / LetDecl) delegate to per-arm
//! sibling fns below, the shared `{ ... }` brace-block shape lives
//! in [`Formatter::fmt_block_braces`], and the signature trio
//! (class-method head / type-params / params) in `fmt_stmt_sigs`.
//!
//! Extracted from `formatter.rs` (2026-05-25, god-file decomp batch 18).

mod bodies;
mod loops;

use crate::ast::{Expr, ExprId, Stmt};

use super::Formatter;
use super::prec::ASSIGN;
use bodies::{ends_open, ends_with_expr};

impl<'a> Formatter<'a> {
    pub(super) fn fmt_stmt(&mut self, s: &Stmt) {
        let inline = self.inline_next;
        self.fmt_stmt_inner(s);
        if !inline {
            self.open_end = ends_with_expr(s).then_some(self.out.len());
        }
    }

    fn fmt_stmt_inner(&mut self, s: &Stmt) {
        match s {
            Stmt::Expr(eid) => {
                // the previous statement, when this one directly follows it
                let prev = self.open_end.filter(|_| !self.inline_next);
                self.write_indent();
                let start = self.out.len();
                self.fmt_expr(*eid);
                self.guard_statement_start(start, prev);
            }
            Stmt::LetDecl {
                mutable,
                name,
                type_ann,
                init,
                is_var,
            } => {
                self.write_indent();
                self.fmt_let_decl_body(*mutable, name, type_ann.as_deref(), *init, *is_var);
            }
            Stmt::UsingDecl {
                name,
                type_ann,
                init,
                is_await,
            } => self.fmt_using_decl(name, type_ann.as_deref(), *init, *is_await),
            Stmt::Return(opt) => self.fmt_return(*opt),
            Stmt::Yield(eid) => {
                self.write_indent();
                self.write("yield ");
                self.fmt_expr(*eid);
            }
            Stmt::YieldInto {
                var,
                type_ann,
                value,
            } => {
                self.write_indent();
                self.write("let ");
                self.write(var);
                if let Some(ann) = type_ann {
                    self.write(": ");
                    self.write_ann(ann, || format!("type of variable `{var}`"));
                }
                self.write(" = yield ");
                self.fmt_expr(*value);
            }
            Stmt::Throw(eid) => {
                self.write_indent();
                self.write("throw ");
                self.fmt_expr(*eid);
            }
            Stmt::Break(label) => self.fmt_break_or_continue("break", label),
            Stmt::Continue(label) => self.fmt_break_or_continue("continue", label),
            Stmt::Labeled { label, body } => {
                self.write_indent();
                self.write(&format!("{label}: "));
                self.fmt_body(body);
            }
            Stmt::Block(stmts) => {
                self.write_indent();
                self.fmt_block_braces(stmts);
            }
            Stmt::Multi(stmts) => {
                // Compiler-synthesized; flatten to back-to-back stmts
                // at the current indent. Should not appear in a
                // pre-desugar AST, but tolerate it for safety.
                for (i, s) in stmts.iter().enumerate() {
                    if i > 0 {
                        self.newline();
                    }
                    self.fmt_stmt(s);
                }
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => self.fmt_if(*cond, then_branch, else_branch.as_deref()),
            Stmt::While { cond, body } => {
                self.write_indent();
                self.write("while (");
                self.fmt_expr(*cond);
                self.write(") ");
                self.fmt_body(body);
            }
            Stmt::DoWhile { body, cond } => {
                self.write_indent();
                self.write("do ");
                self.fmt_body(body);
                self.fmt_after_body(body, "while (");
                self.fmt_expr(*cond);
                self.write(")");
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => self.fmt_for(init.as_deref(), *cond, *step, body),
            Stmt::ForOfSplitIter {
                var_name,
                parent,
                sep,
                body,
            } => self.fmt_for_of_split_iter(var_name, *parent, *sep, body),
            Stmt::ForOf {
                var_name,
                var_type_ann,
                src_ident,
                body,
                ..
            } => {
                self.write_indent();
                self.write("for (let ");
                self.write(var_name);
                if let Some(ann) = var_type_ann {
                    self.write(": ");
                    self.write_ann(ann, || format!("type of loop variable `{var_name}`"));
                }
                self.write(" of ");
                self.write(src_ident);
                self.write(") ");
                self.fmt_body(body);
            }
            Stmt::Try {
                body,
                had_catch,
                catch_param,
                catch_type,
                catch_body,
                finally_body,
            } => self.fmt_try(
                body,
                *had_catch,
                catch_param.as_deref(),
                catch_type.as_deref(),
                catch_body,
                finally_body.as_deref(),
            ),
            Stmt::Switch {
                scrutinee,
                cases,
                default,
                default_at,
            } => self.fmt_switch(*scrutinee, cases, default.as_deref(), *default_at),
            Stmt::FnDecl {
                name,
                type_params,
                params,
                return_type,
                body,
                is_generator,
                span,
            } => {
                let outer = std::mem::replace(&mut self.pos, span.start);
                self.fmt_fn_decl(
                    name,
                    type_params,
                    params,
                    return_type.as_deref(),
                    body,
                    *is_generator,
                );
                self.pos = outer;
            }
            Stmt::TypeDecl {
                name,
                type_params,
                fields,
                ..
            } => self.fmt_type_decl(name, type_params, fields),
            Stmt::AmbientDecl { .. } => {
                unreachable!("only the declaration-file dialect parses an ambient declaration")
            }
            Stmt::ClassDecl {
                name,
                decl_id: _,
                type_params,
                parent,
                is_abstract,
                fields,
                static_init,
                ctor,
                methods,
                static_methods,
            } => self.fmt_class_decl(
                name,
                type_params,
                *parent,
                *is_abstract,
                fields,
                static_init,
                ctor.as_ref(),
                methods,
                static_methods,
            ),
            Stmt::ImportDecl { .. } | Stmt::ExportDecl { .. } => self.fmt_module_decl(s),
        }
    }

    /// `break` / `continue`, with an optional label (ES §14.8/§14.9).
    fn fmt_break_or_continue(&mut self, kw: &str, label: &Option<String>) {
        self.write_indent();
        match label {
            Some(l) => self.write(&format!("{kw} {l}")),
            None => self.write(kw),
        }
    }

    /// `Stmt::If` arm body — `if (c) { ... }` with `else if` chains
    /// emitted inline.
    fn fmt_if(&mut self, cond: ExprId, then_branch: &Stmt, else_branch: Option<&Stmt>) {
        self.write_indent();
        self.write("if (");
        self.fmt_expr(cond);
        self.write(") ");
        self.fmt_body(then_branch);
        if let Some(eb) = else_branch {
            // an `else` after an `if` left open would bind to that `if`
            if ends_open(then_branch) {
                self.refuse("`if` statement");
            }
            self.fmt_after_body(then_branch, "else ");
            self.fmt_body(eb);
        }
    }

    /// Shared LetDecl emission body (no leading indent) — used by the
    /// `Stmt::Return` arm — `return( expr)?`.
    fn fmt_return(&mut self, opt: Option<ExprId>) {
        self.write_indent();
        self.write("return");
        if let Some(eid) = opt {
            self.write(" ");
            self.fmt_expr(eid);
        }
    }

    /// `Stmt::UsingDecl` arm — `using x(: T)? = init;` (RFC
    /// 20260809 B1; the formatter sees the variant only when running
    /// on a raw pre-desugar tree).
    fn fmt_using_decl(&mut self, name: &str, type_ann: Option<&str>, init: ExprId, is_await: bool) {
        self.write_indent();
        if is_await {
            self.write("await ");
        }
        self.write("using ");
        self.write(name);
        if let Some(t) = type_ann {
            self.write(": ");
            self.write_ann(t, || format!("type of variable `{name}`"));
        }
        self.write(" = ");
        self.fmt_prec(init, ASSIGN);
        self.write(";");
    }

    /// `Stmt::LetDecl` arm and [`Self::fmt_for_init`].
    /// `var` must format as `var` — emitting let/const here silently
    /// rewrote `var x` decls (zero-warn surfaced it).
    fn fmt_let_decl_body(
        &mut self,
        mutable: bool,
        name: &str,
        type_ann: Option<&str>,
        init: ExprId,
        is_var: bool,
    ) {
        self.write(if is_var {
            "var "
        } else if mutable {
            "let "
        } else {
            "const "
        });
        self.write(name);
        if let Some(ann) = type_ann {
            self.write(": ");
            self.write_ann(ann, || format!("type of variable `{name}`"));
        }
        if !matches!(self.ast.get_expr(init), Expr::Uninit) {
            self.write(" = ");
            self.fmt_prec(init, ASSIGN);
        }
    }

    /// Emit `{` + newline, the stmt list one level deeper, then the
    /// closing `}` at the current indent — the brace-block shape
    /// shared by the Block arm, try/catch/finally, braced bodies,
    /// class-method bodies and the ArrowFn block body (fmt_expr).
    pub(super) fn fmt_block_braces(&mut self, stmts: &[Stmt]) {
        self.write("{");
        self.newline();
        self.indent += 1;
        for s in stmts {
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

    /// `Stmt::Try` arm body — `try { ... } catch (p: T) { ... }
    /// finally { ... }` with catch/finally sections optional.
    fn fmt_try(
        &mut self,
        body: &[Stmt],
        had_catch: bool,
        catch_param: Option<&str>,
        catch_type: Option<&str>,
        catch_body: &[Stmt],
        finally_body: Option<&[Stmt]>,
    ) {
        self.write_indent();
        self.write("try ");
        self.fmt_block_braces(body);
        if had_catch {
            self.write(" catch");
            if let Some(p) = catch_param {
                self.write(" (");
                self.write(p);
                if let Some(ty) = catch_type {
                    self.write(": ");
                    self.write_ann(ty, || format!("type of catch parameter `{p}`"));
                }
                self.write(")");
            }
            self.write(" ");
            self.fmt_block_braces(catch_body);
        }
        if let Some(fb) = finally_body {
            self.write(" finally ");
            self.fmt_block_braces(fb);
        }
    }

    /// The first slot of a `for (init; cond; step)` head.
    fn fmt_for_init(&mut self, s: &Stmt) {
        // `for (init; ...)` accepts a LetDecl or an ExprStmt as init.
        // Reuse the regular Stmt formatter but with indent suppressed.
        match s {
            Stmt::LetDecl {
                mutable,
                name,
                type_ann,
                init,
                is_var,
            } => self.fmt_let_decl_body(*mutable, name, type_ann.as_deref(), *init, *is_var),
            Stmt::Expr(eid) => self.fmt_expr(*eid),
            Stmt::Multi(decls) => self.fmt_for_init_decls(decls),
            _ => self.refuse("`for` loop head"),
        }
    }

    /// `let a = 1, b = 2` in a `for` head: declarations all of one kind.
    fn fmt_for_init_decls(&mut self, decls: &[Stmt]) {
        let mut kind = None;
        for (i, d) in decls.iter().enumerate() {
            let Stmt::LetDecl {
                mutable,
                name,
                type_ann,
                init,
                is_var,
            } = d
            else {
                return self.refuse("`for` loop head");
            };
            if *kind.get_or_insert((*mutable, *is_var)) != (*mutable, *is_var) {
                return self.refuse("`for` loop head");
            }
            if i == 0 {
                self.fmt_let_decl_body(*mutable, name, type_ann.as_deref(), *init, *is_var);
                continue;
            }
            self.write(", ");
            self.write(name);
            if let Some(ann) = type_ann {
                self.write(": ");
                self.write_ann(ann, || format!("type of variable `{name}`"));
            }
            if !matches!(self.ast.get_expr(*init), Expr::Uninit) {
                self.write(" = ");
                self.fmt_prec(*init, ASSIGN);
            }
        }
    }
}
