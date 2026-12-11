//! Builtin methods whose call answers a double but whose read has no
//! container key: a static of a built-in namespace the program has not
//! bound (`Number.parseFloat`, `Date.UTC`, `performance.now`, …) that
//! the checker's namespace tables type as answering a Number, and the
//! Date methods that answer a Number (§21.4.4, NaN for an invalid
//! date). Lowering calls a runtime function returning `f64` for each,
//! so the slot that receives the result has to be F64; without a key
//! the width walk would read them as no number source at all and leave
//! the slot an integer, which either fails the build or drops the
//! fraction and turns NaN into an integer.

use super::{Analysis, Scope};
use crate::ast::{Expr, ExprId};
use crate::check::Type;

impl<'a> Analysis<'a> {
    /// Whether `read` (a member read, its optional form, or a read
    /// through a string-literal index) names one of those methods: a
    /// Date method answering a Number, or a static on a built-in name
    /// the program does not bind, which the checker's namespace tables
    /// type as a function returning a Number. A program's own binding
    /// of the same name is an ordinary value and answers false.
    pub(super) fn builtin_fn_answers_f64(&self, read: ExprId, scope: &Scope) -> bool {
        let Some((obj, name)) = self.method_read(read) else {
            return false;
        };
        if self.is_date(obj) {
            return date_method_answers_number(name);
        }
        let Expr::Ident(n) = self.ast.get_expr(obj) else {
            return false;
        };
        if self.resolve(n, scope).is_some() {
            return false;
        }
        match self.expr_types.get(&obj) {
            Some(ty @ Type::Object(_)) => namespace_static_answers_f64(ty, name),
            _ => false,
        }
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

/// The namespace statics whose kernel answers `i64`: their slot
/// stays an integer. Keyed by the checker's object type, not by
/// the identifier that names it.
const I64_KERNELS: [(&str, &str); 2] = [("Date", "now"), ("fs", "accessErrno")];

/// A static of a built-in namespace the checker types as answering
/// a Number, lowered to a kernel returning `f64`.
fn namespace_static_answers_f64(obj_ty: &Type, name: &str) -> bool {
    let Type::Object(ns) = obj_ty else {
        return false;
    };
    if I64_KERNELS.contains(&(*ns, name)) {
        return false;
    }
    let number_fn = |t: Option<Result<Type, String>>| matches!(t, Some(Ok(Type::Function(_, ret))) if *ret == Type::Number);
    number_fn(crate::check_type_of_member_namespace::try_match(
        obj_ty, name,
    )) || number_fn(crate::check_type_of_member_namespace_io::try_match(
        obj_ty, name,
    ))
}

#[cfg(test)]
mod tests {
    use super::{I64_KERNELS, date_method_answers_number, namespace_static_answers_f64};
    use crate::check::Type;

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

    /// Every non-Math `(Type::Object("ns"), "a" | "b")` arm of the
    /// checker's namespace tables whose type ends in a function
    /// returning a Number, as (ns, name).
    fn number_statics() -> Vec<(String, String)> {
        let srcs = [
            include_str!("../check_type_of_member_namespace.rs"),
            include_str!("../check_type_of_member_namespace_io.rs"),
            include_str!("../check_type_of_member_namespace_io/fs.rs"),
        ];
        let mut found = Vec::new();
        for src in srcs {
            let mut ns = String::new();
            let mut names: Vec<String> = Vec::new();
            for line in src.lines() {
                if line.contains("fn try_match_math") {
                    break;
                }
                let line = line.trim_end();
                let line = line.strip_suffix(',').unwrap_or(line);
                if let Some(rest) = line.split("(Type::Object(\"").nth(1)
                    && let Some((n, tail)) = rest.split_once("\")")
                {
                    ns = n.to_string();
                    let pat = tail.split(')').next().unwrap_or("");
                    names = (pat.split('"').skip(1).step_by(2))
                        .map(str::to_string)
                        .collect();
                }
                if line.ends_with("Box::new(Type::Number))") && ns != "Math" {
                    found.extend(names.iter().map(|n| (ns.clone(), n.clone())));
                }
            }
        }
        found
    }

    /// A namespace static the checker types as answering a Number is
    /// sized as a double unless its kernel answers `i64`, and each
    /// listed kernel does.
    #[test]
    fn every_number_namespace_static_is_double_or_listed() {
        let want: [(&'static str, &'static str); 7] = [
            ("Number", "parseInt"),
            ("Number", "parseFloat"),
            ("Date", "now"),
            ("Date", "parse"),
            ("Date", "UTC"),
            ("performance", "now"),
            ("fs", "accessErrno"),
        ];
        let mut found = number_statics();
        found.sort();
        let mut listed: Vec<(String, String)> = (want.iter())
            .map(|(n, m)| (n.to_string(), m.to_string()))
            .collect();
        listed.sort();
        assert_eq!(found, listed);
        for (ns, name) in want {
            let f64_slot = namespace_static_answers_f64(&Type::Object(ns), name);
            assert_eq!(f64_slot, !I64_KERNELS.contains(&(ns, name)), "{ns}.{name}");
        }
        let date = include_str!("../ssa_lower_intrinsics_date.rs");
        let at = date
            .find("\"__torajs_date_now_static\"")
            .expect("the Date.now kernel");
        let next3: Vec<&str> = date[at..].lines().skip(1).take(3).collect();
        assert!(next3.iter().any(|l| l.contains("Type::I64")), "{next3:?}");
        let fs = include_str!("../ssa_lower_intrinsics_fs.rs");
        assert!(fs.contains(
            "declare_intrinsic(module, fn_table, ACCESS, &[Type::Str, Type::I64], Type::I64);"
        ));
    }
}
