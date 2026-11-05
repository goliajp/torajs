//! `xs.push(v)` / `xs.unshift(v)` with `v: any`, on a binding without
//! an annotation whose initializer is an array of an object layout.
//!
//! The element type is the compiler's inference from the initializer,
//! and `v` may hold a value of any kind, which §23.1.3.23 appends as it
//! is. An inferred slot never rejects a value at run time (only an
//! annotation the program wrote does), so the binding is `any` from its declaration:
//! its elements are read through the dynamic lane, each as what it is.
//! An annotated binding keeps its element type; the lowering casts the
//! value into it (`ssa_lower_checked_cast::obj`).

use super::Walker;
use crate::ast::{Expr, ExprId};
use crate::check::Type;

impl Walker<'_> {
    pub(super) fn scan_push(&mut self, callee: ExprId, args: &[ExprId]) {
        let Some(types) = self.types else { return };
        let Expr::Member { obj, name } = self.ast.get_expr(callee) else {
            return;
        };
        if !matches!(name.as_str(), "push" | "unshift") {
            return;
        }
        let Some(init) = self.inferred_init(*obj) else {
            return;
        };
        let Some(Type::Array(el)) = types.get(&init) else {
            return;
        };
        // a generator's iterator meeting its twin's is a value of
        // another kind too (`super::twin`)
        if matches!(**el, Type::Struct(_) | Type::ClassRef(_))
            && (args.iter()).any(|a| {
                types.get(a) == Some(&Type::Any) || super::twin::twin_meet(types, self.ast, el, *a)
            })
        {
            self.out.insert(init);
        }
    }
}
