//! Joining two inferred bindings of one type variable.

use crate::check::Type;
use std::collections::HashMap;

/// Structural any-absorbing join of two inferred bindings: equal
/// types join as themselves, `Any` absorbs anything at any depth,
/// and Array joins element-wise (`Array(Any)` ⊔ `Array(Number)` =
/// `Array(Any)`). `None` = genuinely distinct concrete types — the
/// caller keeps the inference-conflict reject. Function shapes stay
/// conflict-on-difference: widening a callback signature would
/// change its calling convention, not just its repr.
pub(super) fn any_absorbing_join(
    a: &Type,
    b: &Type,
    parents: &HashMap<String, Option<String>>,
) -> Option<Type> {
    if a == b {
        return Some(a.clone());
    }
    match (a, b) {
        (Type::Any, _) | (_, Type::Any) => Some(Type::Any),
        (Type::Array(ae), Type::Array(be)) => {
            Some(Type::Array(Box::new(any_absorbing_join(ae, be, parents)?)))
        }
        (Type::Map(ak, av), Type::Map(bk, bv)) => Some(Type::Map(
            Box::new(any_absorbing_join(ak, bk, parents)?),
            Box::new(any_absorbing_join(av, bv, parents)?),
        )),
        // Cluster #6 sibling (rotation 442) — Null is a legal
        // inhabitant of every Nullable(T) and of a match result's
        // decayed Array, so those pairs join instead of conflicting
        // (the t262 harness's `sameValue(s.match(re), null)` shape,
        // both call orders). The join is Any, not the Nullable: a
        // Nullable binding monomorphizes to a bare-Arr param whose
        // retarget-site null guard would throw on the very null the
        // join just admitted, while the boxed-any lane carries null
        // end-to-end (ANY_NULL: `=== null`, print, concat all
        // measured correct). The bare-Array pair rides along because
        // an argument-position match result decays its Nullable
        // before reaching the typevar.
        (Type::Nullable(_), Type::Null)
        | (Type::Null, Type::Nullable(_))
        | (Type::Nullable(_), Type::Nullable(_))
        | (Type::Array(_), Type::Null)
        | (Type::Null, Type::Array(_)) => Some(Type::Any),
        // a type and that type made nullable (`both(n, m)` with `n:
        // number`, `m: number | undefined`): TS binds `T` as their
        // union, which tr carries as Any for the reason just above
        (Type::Nullable(inner), other) | (other, Type::Nullable(inner)) if **inner == *other => {
            Some(Type::Any)
        }
        // 509-03 — a subclass and its ancestor are not two answers to
        // `T`, they are one: every value of the subclass is a value of
        // the ancestor, so the ancestor is what `T` was all along. The
        // t262 harness's `sameValue<T>(a: T, b: T)` hands over
        // `Y.prototype.method()`'s `X` and then a `Y`, which TS binds
        // as `X` and tr refused as a conflict the moment rotation 509
        // gave the dispatch stub its rows' return type. Unrelated
        // classes still conflict — their join is not a class.
        // The Undefined sibling of the Null rows above, on the same
        // reasoning and wider. `undefined` stands beside every
        // concrete type as its absence: TS binds `T` for
        // `sameValue(x[2], undefined)` — a read past an array's
        // length — as `number | undefined`, and Any is tr's one repr
        // that carries both. Null keeps its narrow measured rows;
        // this row is the whole type domain, because a beyond-length
        // read and an absent argument put `undefined` next to every
        // concrete type the suite has.
        (Type::Undefined, _) | (_, Type::Undefined) => Some(Type::Any),
        (Type::ClassRef(x), Type::ClassRef(y)) => class_join(x, y, parents),
        _ => None,
    }
}

/// The nearer of two class names when one descends from the other,
/// and nothing when they are unrelated. A `ClassRef` key carries its
/// type arguments in a `<...>` tail; the chain is spelled without
/// them.
fn class_join(x: &str, y: &str, parents: &HashMap<String, Option<String>>) -> Option<Type> {
    let bare = |k: &str| k.split('<').next().unwrap_or(k).to_string();
    let (bx, by) = (bare(x), bare(y));
    if crate::ast::method_owner_is_in_chain(parents, &bx, &by) {
        Some(Type::ClassRef(x.to_string()))
    } else if crate::ast::method_owner_is_in_chain(parents, &by, &bx) {
        Some(Type::ClassRef(y.to_string()))
    } else {
        None
    }
}
