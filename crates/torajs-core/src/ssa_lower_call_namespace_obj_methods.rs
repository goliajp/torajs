//! Namespace-object method dispatch on constructor identifiers
//! (`Number.<method>` / `String.<method>` / `Math.<method>` / etc).
//! Pulled out of [`crate::ssa_lower::lower_expr_inner`] `Expr::Call`
//! dispatch as chunk-38 of the `Expr::Call` god-arm decomp (chunks
//! 1-37 = ... + BigInt() callable ctor).
//!
//! V3-18 m2.b — Object.prototype subset on constructor-namespace
//! objects:
//!   - `hasOwnProperty(key)` — a literal string key folds to
//!     `torajs_rc::ns_own_key::builtin_own_key`, the same definition
//!     the runtime enumerates own names from; a non-literal key gives
//!     false. The fold does not see the program's writes to or
//!     deletes from the object. args[0] side-effects + drop preserved.
//!   - `propertyIsEnumerable(key)` — always ConstBool(false). Built-
//!     in own properties are non-enumerable per spec. args[0] side-
//!     effects + drop preserved.
//!   - `isPrototypeOf(key)` — always ConstBool(false). args[0] side-
//!     effects + drop preserved.
//!   - `toString()` — interned literal
//!     `"function NS() { [native code] }"`.
//!
//! "Close enough" for the test262 cases probing the call-doesn't-
//! throw behaviour on constructor objects.
//!
//! Returns `Some(op)` on hit; `None` on miss (callee not a Member-
//! Ident, or namespace not in the allowlist, or method not in the
//! four handled names).

use crate::ast::{Expr, ExprId};
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

const NS_ALLOWLIST: &[&str] = &[
    "Number", "String", "Boolean", "Symbol", "BigInt", "Object", "Array", "Math", "JSON",
    "Reflect", "RegExp", "Date", "Error", "Promise", "Map", "Set", "console", "Function",
];

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let Expr::Member {
        obj: recv_id,
        name: m_name,
    } = ctx.ast.get_expr(callee)
    else {
        return None;
    };
    let recv_id = *recv_id;
    let method = m_name.clone();
    let Expr::Ident(ns) = ctx.ast.get_expr(recv_id) else {
        return None;
    };
    let ns = ns.clone();
    if !NS_ALLOWLIST.contains(&ns.as_str()) {
        return None;
    }
    match method.as_str() {
        "hasOwnProperty" | "propertyIsEnumerable" | "isPrototypeOf" => {
            // a literal key folds to the runtime's own-key definition
            // of the object; a non-literal key gives false.
            // propertyIsEnumerable is false: built-in own properties
            // are non-enumerable, so split on the method name.
            let result = if let Some(arg_eid) = args.first()
                && let Expr::String(key) = ctx.ast.get_expr(*arg_eid)
            {
                let is_own = torajs_rc::ns_own_key::builtin_own_key(&ns, &key.to_string_lossy());
                method == "hasOwnProperty" && is_own
            } else {
                false
            };
            if !args.is_empty() {
                // The compile-time fold only inspects the AST; an Ident
                // arg is a borrow (keeps its stake), owned temps
                // release here (old consume+drop stole the stake).
                let arg_val = ctx.lower_expr(args[0]);
                ctx.release_owned_temp(args[0], &arg_val);
            }
            Some(Operand::ConstBool(result))
        }
        "toString" => {
            let s = format!("function {ns}() {{ [native code] }}");
            let v = ctx.intern_string_literal(&s);
            Some(Operand::Value(v))
        }
        _ => None,
    }
}
