//! The census asked about a for-of over an array: can the array it
//! walks change length while the loop runs?
//!
//! A for-of steps the array iterator, which reads the length again at
//! every step (§23.1.5.2.1): a body that shortens the array ends the
//! walk there, and one that appends to it walks on into the new
//! elements. The loop reads the length once only where one of these
//! holds for the whole loop:
//!
//! - **inert**: the body runs only inert code that appends to no array
//!   and writes no element, and the loop does not await.
//! - **fresh**: the source is a value only the loop holds — the
//!   parser's binding for a source expression that is an array
//!   literal, or the new array that `Object.keys` / `values` /
//!   `entries`, a for-in's key list or a string's `split` answers.

use super::loop_side::{Proof, StableSource};
use super::{Census, Ctx};
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::Type;

type Types = std::collections::HashMap<ExprId, Type>;

impl Census {
    /// Does the source `src` of a for-of keep its length while `body`
    /// runs? `i` is the loop's own counter. `None` when nothing proves
    /// it.
    pub(in crate::num_width) fn for_of_walk(
        &self,
        ast: &Ast,
        types: &Types,
        (src, i): (&str, &str),
        body: &Stmt,
        is_await: bool,
    ) -> Option<StableSource> {
        let proof = if self.fresh_for_of_source(ast, types, src) {
            Proof::Fresh
        } else if !is_await
            && !self.hooks
            && !self.extends_array
            && self.stmt_inert(
                &Ctx {
                    ast,
                    types,
                    i,
                    xs: src,
                    grows: false,
                },
                body,
            )
        {
            Proof::Inert
        } else {
            return None;
        };
        Some(StableSource { proof, cb: None })
    }

    /// Is `src` the parser's binding for a source expression that
    /// answers a new array no other code holds? The binding is bound
    /// once and never written (the census keeps only those), and never
    /// captured; a builtin that answers the array is the one the
    /// program sees.
    fn fresh_for_of_source(&self, ast: &Ast, types: &Types, src: &str) -> bool {
        let Some(&init) = self.for_of_src.get(src) else {
            return false;
        };
        if self.hooks || self.captured.contains(src) {
            return false;
        }
        let (callee, args) = match ast.get_expr(init) {
            Expr::Array(_) => return true,
            Expr::Call { callee, args } => (*callee, args),
            _ => return false,
        };
        let Expr::Member { obj, name } = ast.get_expr(callee) else {
            return false;
        };
        let prim = |e: &ExprId| {
            matches!(
                types.get(e),
                Some(Type::Number | Type::String | Type::Boolean | Type::Null | Type::Undefined)
            )
        };
        match (ast.get_expr(*obj), name.as_str()) {
            // the parser's own key list reads no binding named `Object`
            (Expr::Ident(o), "__forinKeys") => o == "Object",
            (Expr::Ident(o), "keys" | "values" | "entries") if o == "Object" => {
                !self.declared.contains("Object") && !self.shadow.writes_static("Object", name)
            }
            // a `Symbol.split` handler may answer an array it keeps
            (_, "split") => {
                matches!(types.get(obj), Some(Type::String))
                    && args.iter().all(prim)
                    && !self.shadow.hook_written("split")
                    && !self.shadow.shadows("String", "split")
            }
            _ => false,
        }
    }
}
