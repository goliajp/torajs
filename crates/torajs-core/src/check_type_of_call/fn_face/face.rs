//! How a function value's face stands against the fn-typed slot it
//! reaches, and the slot's annotation re-spelled in the value's face.

use crate::ast::type_ann::{fnsig, kw};
use crate::check::Type;

/// How a function value's face stands against the fn-typed slot it
/// reaches.
#[derive(Debug, PartialEq)]
pub(crate) enum Face {
    /// Nothing differs in a way the calling convention sees.
    Same,
    /// The slot's annotation re-spelled in the value's face.
    Spelled(String),
    /// The faces differ in a way this lane does not spell.
    Unspelled,
}

/// The param's annotation re-spelled in the value's face: the same
/// repr marker (`__fn` / `__cls`, decided by the closure-param tagger
/// from what flows into the slot), each slot the formal's own spelling
/// where the two agree and the value's where they differ, the return
/// likewise. A `never` return is never read, so it differs from no
/// other return.
pub(crate) fn face_ann(pann: &str, aps: &[Type], aret: &Type, fps: &[Type], fret: &Type) -> Face {
    let t = pann.trim();
    let marker = if fnsig::is_cls(t) {
        "__cls"
    } else if fnsig::is_bare_fn(t) {
        "__fn"
    } else {
        return Face::Unspelled;
    };
    let Some(canon) = crate::num_width::fn_type_canon(t) else {
        return Face::Unspelled;
    };
    let Some((slots, ret)) = crate::num_width::split_fn_type(&canon) else {
        return Face::Unspelled;
    };
    let slots: Vec<&str> = slots.into_iter().filter(|p| !p.is_empty()).collect();
    if slots.len() != fps.len() {
        return Face::Unspelled;
    }
    let mut changed = false;
    let mut out: Vec<String> = Vec::with_capacity(aps.len());
    for (j, a) in aps.iter().enumerate() {
        // a slot past the formal's arity is only ever handed undefined,
        // which the admit limited to `any` / optional; it is spelled but
        // does not call for a clone on its own (the env-first ABI binds
        // an unpassed slot undefined already)
        let Some(f) = fps.get(j) else {
            out.push(match a {
                Type::Nullable(inner, admits) => crate::ast::type_ann::nullish::spell_nullish(
                    *admits,
                    &crate::check::type_to_ann(inner),
                ),
                other => crate::check::type_to_ann(other),
            });
            continue;
        };
        let spelled = slots[j];
        if a.takes_members_of(f) {
            out.push(spelled.to_string());
            continue;
        }
        changed = true;
        match a {
            Type::Any => out.push(kw::any()),
            Type::Nullable(inner, admits) if **inner == *f => {
                out.push(crate::ast::type_ann::nullish::spell_nullish(
                    *admits, spelled,
                ));
            }
            _ => return Face::Unspelled,
        }
    }
    let ret = match (aret, fret) {
        (a, f) if f.takes_members_of(a) => ret.to_string(),
        // the formal discards the value, or the value never returns:
        // the register read is never used
        (_, Type::Void | Type::Undefined) | (Type::Never, _) => ret.to_string(),
        (Type::Any, _)
        | (Type::Number | Type::String | Type::Boolean | Type::BigInt, Type::Any) => {
            changed = true;
            crate::check::type_to_ann(aret)
        }
        _ => return Face::Unspelled,
    };
    if !changed {
        return Face::Same;
    }
    Face::Spelled(crate::ast::type_ann::fnsig::fn_type_ann(
        marker,
        &out.join("|"),
        &ret,
    ))
}

/// How a fn-typed binding's value of type `value_ty` stands against
/// the binding's annotation `ann` (resolved: `ann_ty`): [`face_ann`]
/// over the two signatures. `Spelled` is the annotation an immutable
/// binding takes, so its calls are shaped by what it holds at no
/// run-time cost.
pub(crate) fn let_face_ann(ann: &str, value_ty: &Type, ann_ty: &Type) -> Face {
    let (Type::Function(aps, aret), Type::Function(fps, fret)) = (value_ty, ann_ty) else {
        return Face::Same;
    };
    if aps.iter().chain(fps).any(|t| matches!(t, Type::Rest(_))) {
        return Face::Unspelled;
    }
    face_ann(ann, aps, aret, fps, fret)
}
