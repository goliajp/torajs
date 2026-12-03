//! `Formatter::fmt_expr` — `tr fmt` per-Expr emission. Separate impl
//! block of `Formatter` (Rust allows multiple impl blocks on the
//! same type within a crate). Plus the `binop_str` operator
//! stringifier helper. Parentheses come from the levels in `prec`.
//!
//! Extracted from `formatter.rs` (2026-05-25, god-file decomp batch 17).

use crate::ast::PropKey;
use crate::ast::type_ann::marker;
use crate::ast::{BinOp, Expr, ExprId, Stmt, UnaryOp};
use crate::parser::type_ann_helpers::is_identifier_name;

use super::Formatter;
use super::prec::{ASSIGN, CALL, LOR, REL, SEQ, UNARY, binop_level};

impl<'a> Formatter<'a> {
    /// Write `eid` at the lowest level: a position that takes any
    /// expression, a comma sequence included.
    pub(super) fn fmt_expr(&mut self, eid: ExprId) {
        let e = self.ast.get_expr(eid);
        match e {
            Expr::Jsx(el) => self.fmt_jsx(el),
            // An elision prints as its bare slot — the Array arm's
            // comma-join renders `[0, , 2]`.
            Expr::Elision => {}
            Expr::Ident(n) => self.write(n),
            // a slot's own undefined is the value `undefined`
            Expr::UndefSlot(_) => self.write("undefined"),
            Expr::NewTarget => self.write("new.target"),
            Expr::Number(n) => self.fmt_number(eid, *n),
            Expr::BigInt { digits, radix } => {
                let prefix = match *radix {
                    16 => "0x",
                    2 => "0b",
                    8 => "0o",
                    _ => "",
                };
                self.write(&format!("{prefix}{digits}n"));
            }
            Expr::Bool(b) => self.write(if *b { "true" } else { "false" }),
            Expr::Null => self.write("null"),
            Expr::Uninit => {} // declared-but-uninit; handled by LetDecl
            Expr::String(s) => self.fmt_string_lit(s),
            Expr::Regex { pattern, flags } => {
                self.write("/");
                self.write(pattern);
                self.write("/");
                self.write(flags);
            }
            Expr::Member { obj, name } => {
                self.fmt_object(*obj);
                self.write(".");
                self.write(name);
            }
            Expr::OptChain { obj, name } => {
                self.fmt_prec(*obj, CALL);
                self.write("?.");
                self.write(name);
            }
            Expr::OptIndex { obj, index } => {
                self.fmt_prec(*obj, CALL);
                self.write("?.[");
                self.fmt_expr(*index);
                self.write("]");
            }
            Expr::OptCall { callee, args } => {
                self.fmt_prec(*callee, CALL);
                self.write("?.(");
                self.fmt_comma_list(args);
                self.write(")");
            }
            Expr::Index { obj, index } => {
                self.fmt_prec(*obj, CALL);
                self.write("[");
                self.fmt_expr(*index);
                self.write("]");
            }
            Expr::Call { callee, args } => {
                self.fmt_prec(*callee, CALL);
                self.write("(");
                self.fmt_comma_list(args);
                self.write(")");
            }
            Expr::Assign { target, value } => {
                self.fmt_prec(*target, CALL);
                self.write(" = ");
                self.fmt_prec(*value, ASSIGN);
            }
            Expr::Array(items) => {
                self.write("[");
                self.fmt_comma_list(items);
                self.write("]");
            }
            Expr::Spread { expr } => {
                self.write("...");
                self.fmt_prec(*expr, ASSIGN);
            }
            Expr::ObjectLit { fields } => self.fmt_object_lit(fields),
            Expr::ArrowFn {
                params,
                return_type,
                body,
            } => {
                self.fmt_params(params);
                if let Some(ret) = return_type {
                    self.write(": ");
                    self.write_ann(ret, || "return type of an arrow function".to_string());
                }
                self.write(" => ");
                // The concise-body shape is `[Stmt::Return]`, but a
                // strict-by-inheritance arrow carries a synthetic
                // `"use strict"` in front of it (rotation 632 — the
                // directive is what tells the lowering which [[Set]]
                // kernel this body takes). That statement is never
                // printed, so it must not decide the shape either:
                // probe what will actually be emitted.
                let shown: Vec<&Stmt> = body
                    .iter()
                    .filter(|s| !self.is_synth_strict_directive(s))
                    .collect();
                if shown.len() == 1
                    && let Stmt::Return(Some(eid)) = shown[0]
                {
                    // a concise body opening with `{` would read as a block
                    let start = self.out.len();
                    self.fmt_prec(*eid, ASSIGN);
                    if self.out[start..].starts_with('{') {
                        self.out.insert(start, '(');
                        self.write(")");
                    }
                } else {
                    self.fmt_block_braces(body);
                }
            }
            Expr::Closure { fn_name, captures } => self.fmt_closure_hint(fn_name, captures),
            Expr::This => self.write("this"),
            Expr::New {
                class_name, args, ..
            } => {
                self.write("new ");
                self.write(class_name);
                self.write("(");
                self.fmt_comma_list(args);
                self.write(")");
            }
            Expr::NewDynamic { callee, args } => {
                self.write("new ");
                self.fmt_new_callee(*callee);
                self.write("(");
                self.fmt_comma_list(args);
                self.write(")");
            }
            Expr::Super { args } => {
                self.write("super(");
                self.fmt_comma_list(args);
                self.write(")");
            }
            Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            } => {
                self.fmt_prec(*cond, LOR);
                self.write(" ? ");
                self.fmt_prec(*then_branch, ASSIGN);
                self.write(" : ");
                self.fmt_prec(*else_branch, ASSIGN);
            }
            Expr::TypeOf { expr } => {
                self.write("typeof ");
                self.fmt_prec(*expr, UNARY);
            }
            Expr::Delete { expr } => {
                self.write("delete ");
                self.fmt_prec(*expr, UNARY);
            }
            Expr::InstanceOf { expr, rhs } => self.fmt_binary(*expr, "instanceof", *rhs, REL),
            Expr::Nullish { lhs, rhs } => self.fmt_binary(*lhs, "??", *rhs, LOR),
            Expr::PostIncr {
                target,
                is_inc,
                is_prefix,
            } => {
                let op = if *is_inc { "++" } else { "--" };
                if *is_prefix {
                    self.write(op);
                    self.fmt_prec(*target, CALL);
                } else {
                    self.fmt_prec(*target, CALL);
                    self.write(op);
                }
            }
            // `x!` is kept as an `as` to a marker
            Expr::As { expr, ty_ann } if marker::is_nonnull(ty_ann) => {
                self.fmt_prec(*expr, CALL);
                self.write("!");
            }
            Expr::As { expr, ty_ann } => {
                self.fmt_prec(*expr, REL);
                self.write(" as ");
                self.write_ann(ty_ann, || "type in an `as` expression".to_string());
            }
            Expr::Sequence { left, right } => {
                self.fmt_prec(*left, SEQ);
                self.write(", ");
                self.fmt_prec(*right, ASSIGN);
            }
            Expr::Unary { op, expr } => self.fmt_unary(op, *expr),
            Expr::BinOp { op, left, right } => {
                self.fmt_binary(*left, binop_str(op), *right, binop_level(op))
            }
        }
    }

    /// A number as the source spells it (`0x10`, `1e3`, `1_000`). A
    /// number with no source text of its own falls back to its value.
    fn fmt_number(&mut self, eid: ExprId, n: f64) {
        let spelled = (self.ast.expr_spans.get(eid.0 as usize))
            .filter(|s| s.end > s.start)
            .and_then(|s| self.source.get(s.start as usize..s.end as usize))
            .filter(|t| {
                t.starts_with(|c: char| c.is_ascii_digit() || c == '.')
                    && t.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'_')
            });
        match spelled {
            Some(t) => self.write(t),
            // Prefer integer form when the f64 round-trips;
            // otherwise %g — mirrors `console.log` semantics.
            None if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15 => {
                self.write(&format!("{}", n as i64))
            }
            None => self.write(&format!("{n}")),
        }
    }

    /// The object of a `.` access; a bare integer needs parentheses, or
    /// its `.` would read as a decimal point.
    fn fmt_object(&mut self, obj: ExprId) {
        let start = self.out.len();
        self.fmt_prec(obj, CALL);
        let text = &self.out[start..];
        if !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit() || c == b'_') {
            self.out.insert(start, '(');
            self.write(")");
        }
    }

    /// Comma-separated expr list — the `(a, b, c)` / `[a, b, c]`
    /// interior shared by Call / Array / New / Super.
    fn fmt_comma_list(&mut self, items: &[ExprId]) {
        for (i, a) in items.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            self.fmt_prec(*a, ASSIGN);
        }
    }

    /// Single-quoted string literal with escape folding.
    pub(super) fn fmt_string_lit(&mut self, s: &torajs_wtf8::Wtf8) {
        self.write("'");
        for cp in s.code_points() {
            match char::from_u32(cp) {
                Some('\\') => self.write("\\\\"),
                Some('\'') => self.write("\\'"),
                Some('\n') => self.write("\\n"),
                Some('\t') => self.write("\\t"),
                Some('\r') => self.write("\\r"),
                Some(c) => self.out.push(c),
                // lone surrogate: only an escape can spell it
                None => self.write(&format!("\\u{cp:04x}")),
            }
        }
        self.write("'");
    }

    fn fmt_object_lit(&mut self, fields: &[(PropKey, ExprId)]) {
        self.write("{ ");
        for (i, (n, v)) in fields.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            // shorthand: `{ x }` if value is an ident with the same name
            if let Expr::Ident(vn) = self.ast.get_expr(*v)
                && n == vn
            {
                self.write(&n.to_string_lossy_owned());
            } else {
                self.fmt_prop_key(n);
                self.write(": ");
                self.fmt_prec(*v, ASSIGN);
            }
        }
        self.write(" }");
    }

    /// A property name: bare when it is an identifier name or a plain
    /// integer, quoted otherwise (`'Content-Type'`).
    fn fmt_prop_key(&mut self, key: &PropKey) {
        let k = key.to_string_lossy_owned();
        let integer = !k.is_empty()
            && k.bytes().all(|c| c.is_ascii_digit())
            && (k == "0" || !k.starts_with('0'));
        if is_identifier_name(&k) || integer {
            self.write(&k);
        } else {
            self.fmt_string_lit(key.as_wtf8());
        }
    }

    /// Synthetic shape — only appears post-`lift_arrow_fns`.
    /// Pre-desugar `format()` shouldn't see this. Print
    /// recognizable but unparseable hint so users notice.
    fn fmt_closure_hint(&mut self, fn_name: &str, captures: &[String]) {
        self.write("/*closure ");
        self.write(fn_name);
        self.write(" captures=[");
        for (i, c) in captures.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            self.write(c);
        }
        self.write("]*/");
    }

    fn fmt_unary(&mut self, op: &UnaryOp, expr: ExprId) {
        let s = match op {
            UnaryOp::Not => "!",
            UnaryOp::Neg => "-",
            UnaryOp::BitNot => "~",
            UnaryOp::Plus => "+",
        };
        self.write(s);
        let start = self.out.len();
        self.fmt_prec(expr, UNARY);
        // `- -x` and `- --x` must not run together into `--`
        if matches!(s, "-" | "+") && self.out[start..].starts_with(s) {
            self.out.insert(start, ' ');
        }
    }
}

fn binop_str(op: &BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Mod => "%",
        BinOp::Pow => "**",
        BinOp::LAnd => "&&",
        BinOp::LOr => "||",
        BinOp::Eq => "===",
        BinOp::Neq => "!==",
        BinOp::LooseEq => "==",
        BinOp::LooseNeq => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::UShr => ">>>",
    }
}
