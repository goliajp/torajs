//! The computed-key half of [`ShadowSet::exec_written`]: a write whose
//! key the program does not spell, decided once the checker has typed
//! the receiver and the key.
//!
//! `(r as any)[k] = f` may give a RegExp an own `exec` (or `flags`,
//! `lastIndex`, a protocol symbol) that §22.2.7.1 RegExpExec and the
//! protocol algorithms read, and the syntactic scan cannot tell it from
//! an array store. The types can: a receiver that cannot hold a RegExp
//! (an array, a string, a map) or a key that cannot be a string or a
//! symbol (a number) writes nothing a RegExp would see.

use std::collections::HashMap;

use super::ShadowSet;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;

impl ShadowSet {
    /// Does a checker run that answered `types` need another run with
    /// [`Self::exec_written`] set? Only when no write named `exec` set
    /// it already, some computed-key write may land on a RegExp, and
    /// some String method call's pattern, or some `test` / `exec`
    /// call's receiver, may be a RegExp that call would hand to a
    /// native kernel.
    ///
    /// `values` is the checker's `unions.types`: a dictionary receiver
    /// travels as `any` in `types`, and its value type is kept there.
    pub(crate) fn needs_typed_exec_run(
        &self,
        ast: &Ast,
        (types, held): (&HashMap<ExprId, Type>, &HashMap<ExprId, Type>),
        values: &HashMap<ExprId, Type>,
    ) -> bool {
        !self.exec_written
            && (typed_regexp_arg_call(ast, (types, held)) || typed_regexp_recv_call(ast, types))
            && computed_regexp_write(ast, types, values)
    }

    /// Whether the mark is set, for the lowering's own scan of the
    /// module, which cannot see what a run seeded.
    pub(crate) fn exec_written(&self) -> bool {
        self.exec_written
    }

    /// The lowering's side of [`Self::carry_exec_written`]: the mark the
    /// checker's last run held.
    pub(crate) fn carry_checked_exec(&mut self, written: bool) {
        self.exec_written |= written;
    }

    /// Carry the run-to-run seed: a set `prev` marked written stays so.
    pub(crate) fn carry_exec_written(&mut self, prev: &ShadowSet) {
        self.exec_written |= prev.exec_written;
    }

    /// Mark the set written for the next run ([`Self::needs_typed_exec_run`]).
    pub(crate) fn seed_exec_written(&mut self) {
        self.exec_written = true;
    }
}

/// A `s.<method>(re, …)` whose callee the run did not stand down, `re`
/// typed RegExp, typed `any`, or a read of a binding declared RegExp
/// that holds an `any` value (`held`, the checker's `held_any.reads`):
/// the any-pattern lanes ask the same mark (`ShadowSet::carries_matcher`).
fn typed_regexp_arg_call(
    ast: &Ast,
    (types, held): (&HashMap<ExprId, Type>, &HashMap<ExprId, Type>),
) -> bool {
    ast.exprs.iter().any(|e| {
        let (Expr::Call { callee, args } | Expr::OptCall { callee, args }) = e else {
            return false;
        };
        matches!(ast.get_expr(*callee), Expr::Member { name, .. } if matches!(
            name.as_str(),
            "match" | "matchAll" | "replace" | "replaceAll" | "search" | "split"
        )) && !matches!(types.get(callee), Some(Type::Any))
            && args.first().is_some_and(|a| {
                matches!(types.get(a), Some(Type::RegExp | Type::Any))
                    || held.get(a) == Some(&Type::RegExp)
            })
    })
}

/// A `re.test(s)` / `re.exec(s)` whose callee the run did not stand
/// down, `re` typed RegExp: §22.2.6.16 test calls an own `exec`
/// through RegExpExec, and `re.exec` is a read of it, which the typed
/// kernel calls skip (`ShadowSet::shadows`).
fn typed_regexp_recv_call(ast: &Ast, types: &HashMap<ExprId, Type>) -> bool {
    ast.exprs.iter().any(|e| {
        let (Expr::Call { callee, .. } | Expr::OptCall { callee, .. }) = e else {
            return false;
        };
        matches!(ast.get_expr(*callee), Expr::Member { obj, name }
            if matches!(name.as_str(), "test" | "exec")
                && types.get(obj) == Some(&Type::RegExp))
            && !matches!(types.get(callee), Some(Type::Any))
    })
}

/// A store or update `o[k]` whose receiver may hold a RegExp under a
/// key that may be a string or a symbol. An untyped operand counts. A
/// receiver typed as a dictionary is judged by that type, not by the
/// `any` it travels as; a foreign value that reached a dictionary
/// binding through `any` unchecked is that binding's own boundary.
fn computed_regexp_write(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    values: &HashMap<ExprId, Type>,
) -> bool {
    ast.exprs.iter().any(|e| {
        let target = match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => *target,
            _ => return false,
        };
        let Expr::Index { obj, index } = ast.get_expr(target) else {
            return false;
        };
        let recv = match values.get(obj) {
            Some(d @ Type::Dict(..)) => Some(d),
            _ => types.get(obj),
        };
        recv.is_none_or(|t| may_hold_regexp(ast, t))
            && types.get(index).is_none_or(|t| !is_numeric(t))
    })
}

/// Whether the class `name` has RegExp on its heritage chain, which
/// makes its instances RegExp cells.
fn regexp_heir(ast: &Ast, name: &str) -> bool {
    let mut cur = Some(name);
    // a cycle the checker has not refused yet must not spin the walk
    let mut hops = ast.class_parents.len() + 1;
    while let Some(c) = cur
        && hops > 0
    {
        if ast
            .builtin_class_parents
            .get(c)
            .is_some_and(|p| p == "RegExp")
        {
            return true;
        }
        cur = ast.class_parents.get(c).and_then(|p| p.as_deref());
        hops -= 1;
    }
    false
}

/// Whether a value of type `t` may be a RegExp, decided per variant:
/// a RegExp, an untyped value, a type parameter not yet substituted,
/// and a union or nullable with such a member may be one; a class
/// instance only of a class with RegExp on its heritage chain. A
/// struct type names no class, so it counts when some class of the
/// program extends RegExp. A dictionary is a dictionary-layout heap
/// object, and a RegExp is not assignable to an index-signature type.
pub(crate) fn may_hold_regexp(ast: &Ast, t: &Type) -> bool {
    match t {
        Type::RegExp | Type::Any | Type::TypeVar(_) => true,
        // a global namespace or host object stand-in: none is a RegExp
        // instance today, but the set is open-ended, so it stays a maybe
        Type::Object(_) => true,
        // never a value's type: only the last parameter of a function type
        Type::Rest(_) => false,
        Type::Dict(..)
        | Type::Number
        | Type::String
        | Type::Boolean
        | Type::BigInt
        | Type::Symbol
        | Type::Literal(_)
        | Type::Null
        | Type::Undefined
        | Type::Void
        | Type::Never
        | Type::Array(_)
        | Type::Map(..)
        | Type::Set
        | Type::WeakMap
        | Type::WeakSet
        | Type::WeakRef
        | Type::MapIter(_)
        | Type::ArrIter
        | Type::Date
        | Type::Promise(_)
        | Type::Function(..) => false,
        Type::ClassRef(name) => regexp_heir(ast, name),
        Type::Struct(_) => ast.builtin_class_parents.values().any(|p| p == "RegExp"),
        Type::Nullable(inner, _) => may_hold_regexp(ast, inner),
        Type::Union(members) => members.iter().any(|m| may_hold_regexp(ast, m)),
    }
}

pub(crate) fn is_numeric(t: &Type) -> bool {
    match t {
        Type::Number => true,
        Type::Literal(crate::ast::type_ann::literal::Lit::Num(_)) => true,
        Type::Union(members) => members.iter().all(is_numeric),
        _ => false,
    }
}
