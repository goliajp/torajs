//! Builtin methods whose call answers a double but whose read has no
//! container key: `performance.now` (W3C High Resolution Time §4: a
//! fractional millisecond count) and the Date methods that answer a
//! Number (§21.4.4, NaN for an invalid date). Lowering calls a runtime
//! function returning `f64` for each, so the slot that receives the
//! result has to be F64; without a key the width walk would read them
//! as no number source at all and leave the slot an integer, which
//! either fails the build or drops the fraction and turns NaN into an
//! integer.

use super::{Analysis, Scope};
use crate::ast::{Expr, ExprId};
use crate::check::Type;

impl<'a> Analysis<'a> {
    /// Whether `read` (a member read, its optional form, or a read
    /// through a string-literal index) names one of those methods. A
    /// program's own binding named `performance` is an ordinary object
    /// and answers false.
    ///
    /// Every other spelling of the global `performance`
    /// (`globalThis.performance`, `performance["now"]`, a `.call`, a
    /// destructured `now`) reads the object the injected-globals pass
    /// declares, whose `now()` body is the bare call matched here: those
    /// calls take their width from that method's return.
    pub(super) fn builtin_fn_answers_f64(&self, read: ExprId, scope: &Scope) -> bool {
        let Some((obj, name)) = self.method_read(read) else {
            return false;
        };
        if self.is_date(obj) {
            return date_method_answers_number(name);
        }
        name == "now"
            && matches!(self.ast.get_expr(obj), Expr::Ident(n)
                if n == "performance" && self.resolve(n, scope).is_none())
    }

    /// `(receiver, member name)` of `o.m`, `o?.m`, `o["m"]` or `o?.["m"]`.
    fn method_read(&self, read: ExprId) -> Option<(ExprId, &'a str)> {
        let ast: &'a crate::ast::Ast = self.ast;
        match ast.get_expr(read) {
            Expr::Member { obj, name } | Expr::OptChain { obj, name } => Some((*obj, name)),
            Expr::Index { obj, index } | Expr::OptIndex { obj, index } => {
                match ast.get_expr(*index) {
                    Expr::String(s) => s.as_str().map(|m| (*obj, m)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn is_date(&self, obj: ExprId) -> bool {
        match self.expr_types.get(&obj) {
            Some(Type::Date) => true,
            Some(Type::Nullable(t, _)) => **t == Type::Date,
            _ => false,
        }
    }
}

/// A Date method the checker types as answering a Number.
fn date_method_answers_number(name: &str) -> bool {
    matches!(
        crate::check_type_of_member_date::try_match(name),
        Some(Ok(Type::Function(_, ret))) if *ret == Type::Number
    )
}

#[cfg(test)]
mod tests {
    use super::date_method_answers_number;

    /// The Date lowering's kernel table, read off its source: each arm
    /// `"m" | "n" => (ctx.intrinsics.k, Type::T)` as (names, is f64).
    fn lowered_kernels() -> Vec<(Vec<String>, bool)> {
        let src = include_str!("../ssa_lower_call_date_methods.rs");
        let body = src
            .split("fn resolve_intrinsic(")
            .nth(1)
            .expect("the kernel table");
        (body.lines())
            .take_while(|l| !l.contains("_ => unreachable!()"))
            .filter(|l| l.contains("=> (ctx.intrinsics."))
            .map(|l| {
                let (pat, ret) = l.split_once("=>").expect("an arm");
                let names = (pat.split('|'))
                    .map(|n| n.trim().trim_matches('"').to_string())
                    .collect();
                (names, ret.trim_end().ends_with("Type::F64),"))
            })
            .collect()
    }

    /// A Date method the checker types as answering a Number lowers to
    /// a kernel returning `f64`, NaN included, and no other one does.
    #[test]
    fn every_number_date_method_lowers_to_a_double() {
        let table = lowered_kernels();
        let names: Vec<&String> = table.iter().flat_map(|(ns, _)| ns).collect();
        for n in [
            "getTime",
            "valueOf",
            "getUTCDay",
            "setTime",
            "setHours",
            "getYear",
        ] {
            assert!(names.iter().any(|m| *m == n), "{n} missing from the table");
        }
        for (ns, f64_ret) in &table {
            for n in ns {
                assert_eq!(date_method_answers_number(n), *f64_ret, "{n}");
            }
        }
        assert!(!date_method_answers_number("toISOString"));
    }
}
