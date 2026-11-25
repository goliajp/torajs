//! The for-of arm of the statement walk.

use super::super::{Analysis, Scope};
use crate::ast::{Expr, ExprId, Stmt};

impl Analysis<'_> {
    /// What a for-of over an indexed source contributes: the element
    /// binding's width, fed by the read the parser pre-built, then the
    /// read and the body.
    pub(super) fn walk_for_of(
        &mut self,
        var_name: &str,
        elem_expr: ExprId,
        body: &Stmt,
        is_await: bool,
        scope: &Scope,
    ) {
        // The element binding is fed by the indexed read the
        // parser pre-built (`src[i]`): a scalar width dependency via
        // width_of plus a guarded alias for container elements.
        let key = if scope.fn_name.is_empty() {
            self.keys.global(var_name)
        } else {
            self.keys.local(scope.fn_name, var_name)
        };
        let w = self.flow(elem_expr, scope);
        self.add_constraint(key, w);
        // a `Map<K, number>` values() source steps an f64 on the
        // typed lane (`ssa_lower_map_num_lane`), sentinel included
        if let Expr::Index { obj, .. } = self.ast.get_expr(elem_expr)
            && matches!(self.expr_types.get(obj),
                Some(crate::check::Type::MapIter(t)) if **t == crate::check::Type::Number)
        {
            self.add_constraint(key, super::super::magnitude::f64_flow());
        }
        // a `for await` the any lane steps holds the runtime's
        // value, at no width the program's slots can vouch for
        if is_await
            && let Expr::Index { obj, .. } = self.ast.get_expr(elem_expr)
            && !crate::ssa_lower_stmt_for_of::for_await_steps_array(
                matches!(self.expr_types.get(obj), Some(crate::check::Type::Array(_))),
                || {
                    *self.array_iteration_shadowed.get_or_init(|| {
                        crate::builtin_proto_shadow::collect_shadowed_builtin_methods(self.ast)
                            .shadows_iteration("Array")
                    })
                },
            )
        {
            self.add_constraint(key, super::super::magnitude::f64_flow());
        }
        self.alias_guarded(key, elem_expr, scope);
        self.walk_expr(elem_expr, scope);
        self.for_of_walk_stable(elem_expr, body, is_await);
        self.mag_loop(None, scope, |a| a.walk_stmt(body, scope));
    }
}
