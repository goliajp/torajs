//! Whether a cast's face reads a function return the value does not
//! promise, anywhere inside it.
//!
//! A cast moves no function. A typed call through the cast face calls
//! the function the value put there under that function's own
//! signature: a `=> void` slot's literal (`[cb] as (() => number[])[]`,
//! `{ f: cb } as { f: () => number[] }`, also through `as unknown`)
//! answers nothing. The checker reads such a cast as `any`, whose
//! calls take the boxed entry, which answers what the body returns.
//!
//! A value that is of any kind at its source (a binding typed `any`)
//! was boxed whole, and its cast reads it under the target face, so a
//! cell in it is called by that face's signature. A `=> void` slot's
//! literal in it would answer nothing only through its void entry, so
//! the cast keeps its face and the round drops every void entry
//! (`void_widen`).

use std::collections::HashSet;

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use crate::check_type_of_call_callback_subtype::void_widen;

/// Does a call through some function inside `target` read a return
/// that the value of `expr` (typed `value`) does not promise at the
/// same place? A parameter swaps the two: the function a call hands
/// in through the target face is read by the value's own function.
/// Assertions below this one (`[cb] as unknown`) move nothing either,
/// so the value is read as its source typed it.
///
/// A function face asserted on a value of any kind is left out: its
/// calls already take the boxed entry.
pub(crate) fn reads_unpromised(
    checker: &Checker,
    ast: &Ast,
    target: &Type,
    (expr, value): (ExprId, &Type),
) -> bool {
    if matches!((target, value), (Type::Function(..), Type::Any)) {
        return false;
    }
    let mut source = expr;
    while let Expr::As { expr, .. } = ast.get_expr(source) {
        source = *expr;
    }
    let value = match value {
        Type::Any => checker.expr_types.get(&source).unwrap_or(value),
        _ => value,
    };
    let mut walk = Walk {
        checker,
        pairs: HashSet::new(),
        classes: HashSet::new(),
    };
    if matches!(value, Type::Any) {
        if walk.holds(target, true) {
            void_widen::widen();
        }
        return false;
    }
    walk.reads_unpromised(target, value)
}

fn reads(ret: &Type) -> bool {
    !matches!(ret, Type::Void | Type::Undefined | Type::TypeVar(_))
}

/// The type pairs met at a class reference and the classes already
/// walked, so a recursive layout stays finite.
struct Walk<'c> {
    checker: &'c Checker,
    pairs: HashSet<(String, String)>,
    classes: HashSet<String>,
}

impl Walk<'_> {
    fn resolve(&self, t: &Type) -> Type {
        crate::check::resolve_class_ref(
            t,
            &self.checker.class_structs,
            &self.checker.aliases,
            &self.checker.generic_alias_decls,
        )
    }

    fn reads_unpromised(&mut self, reader: &Type, writer: &Type) -> bool {
        match (reader, writer) {
            // a call through an `any` face takes the boxed entry
            (Type::Any, _) => false,
            (_, Type::Any) => self.holds(reader, true),
            (Type::Rest(r) | Type::Nullable(r), _) => self.reads_unpromised(r, writer),
            (_, Type::Rest(w) | Type::Nullable(w)) => self.reads_unpromised(reader, w),
            (Type::Union(rs), _) => rs.iter().any(|r| self.reads_unpromised(r, writer)),
            (_, Type::Union(ws)) => ws.iter().any(|w| self.reads_unpromised(reader, w)),
            // a pair met again is a cycle through a recursive layout,
            // which the first meeting walks
            (Type::ClassRef(_), _) | (_, Type::ClassRef(_)) => {
                if !self
                    .pairs
                    .insert((format!("{reader:?}"), format!("{writer:?}")))
                {
                    return false;
                }
                let (r, w) = (self.resolve(reader), self.resolve(writer));
                !matches!(r, Type::ClassRef(_))
                    && !matches!(w, Type::ClassRef(_))
                    && self.reads_unpromised(&r, &w)
            }
            (Type::Function(rp, rr), Type::Function(wp, wr)) => {
                (reads(rr) && matches!(**wr, Type::Void | Type::Undefined))
                    || self.reads_unpromised(rr, wr)
                    || rp.iter().zip(wp).any(|(r, w)| self.reads_unpromised(w, r))
            }
            (Type::Array(r), Type::Array(w)) | (Type::Promise(r), Type::Promise(w)) => {
                self.reads_unpromised(r, w)
            }
            (Type::Map(rk, rv), Type::Map(wk, wv)) | (Type::Dict(rk, rv), Type::Dict(wk, wv)) => {
                self.reads_unpromised(rk, wk) || self.reads_unpromised(rv, wv)
            }
            (Type::Struct(rf), Type::Struct(wf)) => rf.iter().any(|(k, r)| {
                wf.iter()
                    .find(|(n, _)| n == k)
                    .is_some_and(|(_, w)| self.reads_unpromised(r, w))
            }),
            _ => false,
        }
    }

    /// With `reader`, does `t` hold a function whose return its calls
    /// read, or one that is handed a function (over a value of any
    /// kind either may meet a function returning nothing)? Without,
    /// does it hold a function at all?
    fn holds(&mut self, t: &Type, reader: bool) -> bool {
        match t {
            Type::Function(ps, ret) => {
                !reader
                    || reads(ret)
                    || self.holds(ret, true)
                    || ps.iter().any(|p| self.holds(p, false))
            }
            Type::Rest(t) | Type::Nullable(t) | Type::Array(t) | Type::Promise(t) => {
                self.holds(t, reader)
            }
            Type::Map(k, v) | Type::Dict(k, v) => self.holds(k, reader) || self.holds(v, reader),
            Type::Union(ts) => ts.iter().any(|t| self.holds(t, reader)),
            Type::Struct(fs) => fs.iter().any(|(_, t)| self.holds(t, reader)),
            Type::ClassRef(n) if self.classes.insert(n.clone()) => {
                let r = self.resolve(t);
                !matches!(r, Type::ClassRef(_)) && self.holds(&r, reader)
            }
            _ => false,
        }
    }
}
