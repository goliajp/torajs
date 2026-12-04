//! Callee resolution helper for `LowerCtx<'a>` extracted from
//! `ssa_lower.rs` chunk 392 — Path A.3-batch13.
//!
//! Single method:
//!
//! - `resolve_callee(eid)` — ExprId → FuncId resolution for direct
//!   function calls. Handles two receiver shapes:
//!   - `Expr::Ident(name)` → look up in `self.fn_table`
//!   - `Expr::Member { obj, name }` → dispatch on the receiver identity:
//!     - `Math.<method>` → `intrinsics.math_*` (36 methods)
//!     - `Date.<static>` → `intrinsics.date_*` (now / parse / UTC)
//!     - `fs.<method>` → `intrinsics.fs_*` (7 methods)
//!     - `process.<method>` → `intrinsics.process_*` (exit / cwd)
//!     - `process.{stdout,stderr}.write` → `intrinsics.process_*_write`
//!     - `Bun.<method>` → aliased intrinsics (write → fs_write_file_sync)
//!
//! Fn-typed locals are handled BEFORE this in `lower_expr`'s Call arm
//! (CallIndirect path). `console.log(...)` is handled by the top-level
//! shortcut in `lower_top_stmt`, so it never reaches here as a regular
//! Call. Unknown member shapes panic with a diagnostic message.
//!
//! Method body is byte-for-byte preserved from the source; the sibling
//! reaches LowerCtx fields via `impl<'a> super::LowerCtx<'a>`, so call
//! sites need zero edits.

use crate::ast::{Expr, ExprId};
use crate::modules::load_builtin::is_process;
use crate::ssa::{FuncId, Kernel};
use crate::ssa_lower::LowerCtx;

/// The function a direct call names: a runtime kernel, or a function
/// of the user's side that only a call entry calls.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Resolved {
    Kernel(Kernel),
    User(FuncId),
}

impl Resolved {
    pub(crate) fn fid(self) -> FuncId {
        match self {
            Resolved::Kernel(k) => k.fid(),
            Resolved::User(f) => f,
        }
    }
}

impl From<Kernel> for Resolved {
    fn from(k: Kernel) -> Resolved {
        Resolved::Kernel(k)
    }
}

impl<'a> LowerCtx<'a> {
    pub(crate) fn resolve_callee(&self, eid: ExprId) -> Resolved {
        match self.ast.get_expr(eid) {
            Expr::Ident(name) => {
                // Resolve direct fn calls: callee Ident matches a global
                // FnDecl. Fn-typed locals are handled BEFORE this in
                // `lower_expr`'s Call arm (CallIndirect path).
                match self.fn_table.get(name) {
                    Some(f) => match self.fn_table.kernel(name) {
                        Some(k) => k.into(),
                        None => Resolved::User(*f),
                    },
                    None => panic!("ssa-lower: unknown function `{name}`"),
                }
            }
            // Member call — currently only `Math.<method>` resolves here.
            // `console.log(...)` is handled by the top-level shortcut in
            // `lower_top_stmt`, so it never reaches here as a regular Call.
            Expr::Member { obj, name } => {
                let is_math = matches!(self.ast.get_expr(*obj), Expr::Ident(n) if n == "Math");
                if is_math {
                    return match name.as_str() {
                        "sqrt" => self.intrinsics.math_sqrt.into(),
                        "abs" => self.intrinsics.math_abs.into(),
                        "floor" => self.intrinsics.math_floor.into(),
                        "ceil" => self.intrinsics.math_ceil.into(),
                        "log" => self.intrinsics.math_log.into(),
                        "exp" => self.intrinsics.math_exp.into(),
                        "pow" => self.intrinsics.math_pow.into(),
                        "min" => self.intrinsics.math_min.into(),
                        "max" => self.intrinsics.math_max.into(),
                        "sign" => self.intrinsics.math_sign.into(),
                        "round" => self.intrinsics.math_round.into(),
                        "trunc" => self.intrinsics.math_trunc.into(),
                        "sin" => self.intrinsics.math_sin.into(),
                        "cos" => self.intrinsics.math_cos.into(),
                        "tan" => self.intrinsics.math_tan.into(),
                        "asin" => self.intrinsics.math_asin.into(),
                        "acos" => self.intrinsics.math_acos.into(),
                        "atan" => self.intrinsics.math_atan.into(),
                        "atan2" => self.intrinsics.math_atan2.into(),
                        "log2" => self.intrinsics.math_log2.into(),
                        "log10" => self.intrinsics.math_log10.into(),
                        "cbrt" => self.intrinsics.math_cbrt.into(),
                        "sinh" => self.intrinsics.math_sinh.into(),
                        "cosh" => self.intrinsics.math_cosh.into(),
                        "tanh" => self.intrinsics.math_tanh.into(),
                        "asinh" => self.intrinsics.math_asinh.into(),
                        "acosh" => self.intrinsics.math_acosh.into(),
                        "atanh" => self.intrinsics.math_atanh.into(),
                        "expm1" => self.intrinsics.math_expm1.into(),
                        "log1p" => self.intrinsics.math_log1p.into(),
                        "imul" => self.intrinsics.math_imul.into(),
                        "clz32" => self.intrinsics.math_clz32.into(),
                        "fround" => self.intrinsics.math_fround.into(),
                        "f16round" => self.intrinsics.math_f16round.into(),
                        "sumPrecise" => self.intrinsics.math_sum_precise.into(),
                        "random" => self.intrinsics.math_random.into(),
                        other => {
                            panic!("ssa-lower: unknown Math method `{other}`")
                        }
                    };
                }
                /* v0.2 #2 — Date.<static>. */
                let is_date = matches!(self.ast.get_expr(*obj), Expr::Ident(n) if n == "Date");
                if is_date {
                    return match name.as_str() {
                        "now" => self.intrinsics.date_now_static.into(),
                        "parse" => self.intrinsics.date_parse_iso.into(),
                        "UTC" => self.intrinsics.date_utc_components.into(),
                        other => panic!("ssa-lower: unknown Date static method `{other}`"),
                    };
                }
                /* v0.3 #1 — fs.<method>. */
                let is_fs = matches!(self.ast.get_expr(*obj), Expr::Ident(n) if crate::modules::load_builtin::builtin_namespace(n) == Some("fs"));
                if is_fs {
                    return match name.as_str() {
                        "readFileSync" => self.intrinsics.fs_read_file_sync.into(),
                        "writeFileSync" => self.intrinsics.fs_write_file_sync.into(),
                        "existsSync" => self.intrinsics.fs_exists_sync.into(),
                        "appendFileSync" => self.intrinsics.fs_append_file_sync.into(),
                        "unlinkSync" => self.intrinsics.fs_unlink_sync.into(),
                        "mkdirSync" => self.intrinsics.fs_mkdir_sync.into(),
                        "readdirSync" => self.intrinsics.fs_readdir_sync.into(),
                        "accessErrno" => self
                            .fn_table
                            .kernel(crate::ssa_lower_intrinsics_fs::ACCESS)
                            .expect("declared with its kernel")
                            .into(),
                        "errnoCode" => self
                            .fn_table
                            .kernel(crate::ssa_lower_intrinsics_fs::ERRNO_CODE)
                            .expect("declared with its kernel")
                            .into(),
                        "errnoText" => self
                            .fn_table
                            .kernel(crate::ssa_lower_intrinsics_fs::ERRNO_TEXT)
                            .expect("declared with its kernel")
                            .into(),
                        "inspectStr" => self
                            .fn_table
                            .kernel(crate::ssa_lower_intrinsics_fs::INSPECT_STR)
                            .expect("declared with its kernel")
                            .into(),
                        other => panic!("ssa-lower: unknown fs method `{other}`"),
                    };
                }
                if matches!(self.ast.get_expr(*obj), Expr::Ident(n) if n == "performance") {
                    return match name.as_str() {
                        "now" => self
                            .fn_table
                            .kernel(crate::ssa_lower_intrinsics_date::perf::NOW)
                            .expect("declared with its kernel")
                            .into(),
                        other => panic!("ssa-lower: unknown performance method `{other}`"),
                    };
                }
                /* v0.3 #3 — process.<method>. */
                if matches!(self.ast.get_expr(*obj), Expr::Ident(n) if is_process(n)) {
                    return match name.as_str() {
                        "exit" => self.intrinsics.process_exit.into(),
                        "cwd" => self.intrinsics.process_cwd.into(),
                        other => panic!("ssa-lower: unknown process method `{other}`"),
                    };
                }
                /* T-03 (v0.3.0) — process.{stdout, stderr}.write(s).
                 * The receiver here is a Member, not an Ident, so
                 * dispatch on the inner Member shape. */
                if let Expr::Member {
                    obj: inner_obj,
                    name: inner_name,
                } = self.ast.get_expr(*obj).clone()
                    && matches!(self.ast.get_expr(inner_obj), Expr::Ident(n) if is_process(n))
                {
                    return match (inner_name.as_str(), name.as_str()) {
                        ("stdout", "write") => self.intrinsics.process_stdout_write.into(),
                        ("stderr", "write") => self.intrinsics.process_stderr_write.into(),
                        other => panic!(
                            "ssa-lower: unsupported process.{}.{} call",
                            other.0, other.1
                        ),
                    };
                }
                /* v0.3 #2 — Bun.<method>. Aliases to existing intrinsics. */
                let is_bun = matches!(self.ast.get_expr(*obj), Expr::Ident(n) if n == "Bun");
                if is_bun {
                    return match name.as_str() {
                        "write" => self.intrinsics.fs_write_file_sync.into(),
                        other => panic!("ssa-lower: unknown Bun method `{other}`"),
                    };
                }
                panic!("ssa-lower: unsupported member call shape: {name}")
            }
            other => panic!("ssa-lower: unsupported callee form: {other:?}"),
        }
    }
}
