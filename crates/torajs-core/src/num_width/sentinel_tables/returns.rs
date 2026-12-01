//! Whether a function body hands the `undefined` sentinel back.

use super::super::Analysis;
use super::{SentinelTables, is_sentinel_source};
use crate::ast::type_ann::kw;
use crate::ast::{Expr, Stmt};
use crate::ssa::id_hash::HashSet;

/// True when some `return` in `body` hands back a value that may be
/// the `undefined` answer: an index read past the end, a `find` /
/// `findLast` / `at` miss, or a `pop` / `shift` on an empty array.
/// Those already put their width's sentinel in the slot; without this
/// the caller reads it as a plain value and prints NaN (or answers
/// `typeof` "string" for the immortal cell).
///
/// A value parked in a local first (`const m = xs.find(...); return m`)
/// counts too — the binding is recorded on the way past, mirroring how
/// the in-function consumers track the same shape through
/// `undefable_f64_lets` / `nullable_str_lets`.
///
/// So does an `any` value handed back under a `number` return: the
/// return lowers it into the F64 slot keeping `undefined` as the
/// sentinel (`ssa_lower_anyv_number::to_f64_slot`).
pub(in crate::num_width) fn body_returns_sentinel(
    a: &Analysis<'_>,
    (fn_name, ret): (&str, &str),
    body: &[Stmt],
    t: &SentinelTables,
) -> bool {
    let any_into_number = ret == kw::NUMBER;
    // Handing back a parameter a call site tainted passes the sentinel
    // straight through, the same way handing back the read itself does.
    let mut lets: HashSet<String> = a
        .fn_params
        .get(fn_name)
        .into_iter()
        .flatten()
        .filter(|p| t.params.contains(&(fn_name.to_string(), (*p).clone())))
        .cloned()
        .collect();
    fn walk(
        a: &Analysis<'_>,
        stmts: &[Stmt],
        lets: &mut HashSet<String>,
        cx: (&SentinelTables, bool),
    ) -> bool {
        let (t, any_into_number) = cx;
        stmts.iter().any(|s| match s {
            Stmt::LetDecl { name, init, .. } => {
                if is_sentinel_source(a, *init, t) {
                    lets.insert(name.clone());
                }
                false
            }
            // An assignment taints its binding exactly as a
            // declaration does; only the declaration was read, so
            // `let a: number = 0; a = zs[9]; return a` printed NaN.
            Stmt::Expr(e) => {
                if let Expr::Assign { target, value } = a.ast.get_expr(*e)
                    && let Expr::Ident(n) = a.ast.get_expr(*target)
                    && is_sentinel_source(a, *value, t)
                {
                    lets.insert(n.clone());
                }
                false
            }
            Stmt::Return(Some(eid)) => {
                is_sentinel_source(a, *eid, t)
                    || matches!(a.ast.get_expr(*eid), Expr::Ident(n) if lets.contains(n))
                    || (any_into_number
                        && matches!(a.expr_types.get(eid), Some(crate::check::Type::Any)))
            }
            Stmt::Block(inner) | Stmt::Multi(inner) => walk(a, inner, lets, cx),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                walk(a, std::slice::from_ref(then_branch), lets, cx)
                    || else_branch
                        .as_deref()
                        .is_some_and(|e| walk(a, std::slice::from_ref(e), lets, cx))
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::Labeled { body, .. } => walk(a, std::slice::from_ref(body), lets, cx),
            Stmt::Try {
                body,
                catch_body,
                finally_body,
                ..
            } => {
                walk(a, body, lets, cx)
                    || walk(a, catch_body, lets, cx)
                    || finally_body
                        .as_deref()
                        .is_some_and(|f| walk(a, f, lets, cx))
            }
            _ => false,
        })
    }
    walk(a, body, &mut lets, (t, any_into_number))
}
