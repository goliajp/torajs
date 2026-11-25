//! What an unannotated binding's initializer gives it.

use super::super::type_ann::{array, kw};
use super::super::{Ast, Expr, ExprId};

/// The annotation a literal / declared-return call / `new Map<K, V>()`
/// initializer gives an unannotated binding.
pub(in crate::ast) fn let_init_ann(
    ast: &Ast,
    eid: ExprId,
    declared_rets: &std::collections::HashMap<String, String>,
) -> Option<String> {
    match ast.get_expr(eid) {
        Expr::Number(_) => Some(kw::number()),
        Expr::String(_) => Some(kw::string()),
        Expr::Bool(_) => Some(kw::boolean()),
        // every element has to name the same type: the first alone
        // reads a tuple such as `["hour", 1n]` as `string[]`
        Expr::Array(els) if !els.is_empty() => {
            let first = let_init_ann(ast, els[0], declared_rets)?;
            els[1..]
                .iter()
                .all(|e| let_init_ann(ast, *e, declared_rets).as_deref() == Some(first.as_str()))
                .then(|| array::suffix_array(first))
        }
        // a call to a function that declares what it returns,
        // including the factory a `new C()` has become by now, so
        // `const c = new C()` binds `C` and a method call on one
        // of its fields has a receiver type; only a declared return
        // counts: a sniffed one is a guess, and this table is read
        // as if it were an annotation
        Expr::Call { callee, .. } => match ast.get_expr(*callee) {
            Expr::Ident(fname) => declared_rets.get(fname).cloned(),
            _ => None,
        },
        // `new Map<string, number>()` / `new Set<number>()`: the
        // explicit instantiation spelling carried on the New node
        // is the binding's ann (`Map<string|number>`, the same
        // flat form parse_type_ann produces)
        Expr::New {
            class_name,
            type_args,
            ..
        } if matches!(class_name.as_str(), "Map" | "Set") && !type_args.is_empty() => {
            Some(array::generic(class_name, type_args))
        }
        _ => None,
    }
}
