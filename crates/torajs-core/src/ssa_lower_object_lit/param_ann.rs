//! The annotation of the parameter an argument of an indirect call is
//! passed to, spelled from the callee's checked type.
//!
//! A call through a function value (a closure, a function pointer, a
//! field holding one, a virtual method) names no declaration whose
//! parameter annotations it could read, yet its object literal argument
//! is laid out as the parameter's type, and an `any` member of it
//! crosses into a typed field only through the checked cast that
//! annotation drives ([`super::declared::cast_member`]). The checker
//! typed the callee, so the parameter's type is known: an object type
//! spells as an object type literal (`__inlobj(..)`) with its members'
//! nullish and optional marks, a class as its name.

use crate::ast::{Expr, ExprId};
use crate::check::Type;
use crate::check_type_ann::spell_nullish;
use crate::ssa_lower::LowerCtx;

impl LowerCtx<'_> {
    /// The annotation of the parameter that `arg`, an argument the
    /// source wrote in call `call`, is passed to, read off the checked
    /// type of the callee; `None` when that is no function type, or the
    /// parameter's type has no spelling a checked cast reads.
    pub(crate) fn indirect_param_ann(&self, call: ExprId, arg: ExprId) -> Option<String> {
        let Expr::Call { callee, args } = self.ast.get_expr(call) else {
            return None;
        };
        let i = args.iter().position(|a| *a == arg)?;
        let Some(Type::Function(params, _)) = self.expr_types.get(callee) else {
            return None;
        };
        // the literal itself is never nullish
        let param = match params.get(i)? {
            Type::Nullable(inner, _) => inner,
            p => p,
        };
        matches!(param, Type::Struct(_) | Type::ClassRef(_) | Type::Array(_))
            .then(|| spell(param))
            .flatten()
    }
}

/// `ty` as the annotation the parser spells it with, `None` for a type
/// that names a type variable or a member no annotation can spell.
fn spell(ty: &Type) -> Option<String> {
    match ty {
        Type::Struct(fields) => {
            let mut parts = Vec::with_capacity(fields.len());
            for (k, ft) in fields.iter() {
                let name = k.lossy();
                if name.contains([':', '|', '(', ')', '?']) {
                    return None;
                }
                let opt = if fields.is_optional(k) { "?" } else { "" };
                parts.push(format!("{name}{opt}:{}", spell_field(ft)?));
            }
            Some(format!("__inlobj({})", parts.join("|")))
        }
        Type::ClassRef(name) => Some(name.clone()),
        Type::Array(elem) => Some(format!("{}[]", spell(elem)?)),
        Type::Nullable(inner, n) => Some(spell_nullish(*n, &spell(inner)?)),
        Type::Function(args, ret) => spell_fn("__fn", args, ret),
        other => spelled_leaf(other).then(|| crate::check::type_to_ann(other)),
    }
}

/// A member's annotation: a function-typed member is a closure slot.
fn spell_field(ty: &Type) -> Option<String> {
    match ty {
        Type::Nullable(inner, n) => Some(spell_nullish(*n, &spell_field(inner)?)),
        Type::Function(args, ret) => spell_fn("__cls", args, ret),
        other => spell(other),
    }
}

fn spell_fn(marker: &str, args: &[Type], ret: &Type) -> Option<String> {
    let parts: Option<Vec<String>> = args.iter().map(spell).collect();
    let (parts, ret) = (parts?.join("|"), spell(ret)?);
    Some(crate::type_ann_fnsig::fn_type_ann(marker, &parts, &ret))
}

/// Whether [`crate::check::type_to_ann`] spells `ty` without meeting
/// a type variable (it has no spelling for one).
fn spelled_leaf(ty: &Type) -> bool {
    match ty {
        Type::TypeVar(_) => false,
        Type::Map(k, v) | Type::Dict(k, v) => spelled_leaf(k) && spelled_leaf(v),
        Type::MapIter(t) | Type::Rest(t) | Type::Promise(t) | Type::Array(t) => spelled_leaf(t),
        Type::Nullable(t, _) => spelled_leaf(t),
        Type::Union(ts) => ts.iter().all(spelled_leaf),
        Type::Function(args, ret) => args.iter().all(spelled_leaf) && spelled_leaf(ret),
        Type::Struct(fields) => fields.iter().all(|(_, t)| spelled_leaf(t)),
        _ => true,
    }
}
