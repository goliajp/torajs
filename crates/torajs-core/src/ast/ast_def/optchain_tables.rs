//! The marks the parser and the optional-chain desugar leave on the
//! calls and parentheses of an optional chain.

use std::collections::{HashMap, HashSet};

use super::super::ExprId;

#[derive(PartialEq, Debug, Clone, Default)]
pub struct OptChains {
    /// Calls that were written as an optional chain ending in a call
    /// (`a?.m(args)`, `a?.[k](args)`): the Call's ExprId → the BASE.
    ///
    /// `desugar_optchain_calls` makes the callee a `Member` / `Index`
    /// (§13.3.9's hit branch); the lowering wraps the call in a nullish
    /// guard on the base, evaluated once, with the arguments inside.
    /// The callee reads the base non-null.
    pub calls: HashMap<ExprId, ExprId>,
    /// Optional chains written in parentheses: `(a?.m).call(t)` ends
    /// the chain at `)`, so the call past it does not short-circuit.
    pub paren: HashSet<ExprId>,
    /// The `(a?.m)(args)` subset of `calls`: a nullish base calls
    /// `undefined`, so the guard's miss branch throws.
    pub paren_calls: HashSet<ExprId>,
}
