//! W4 — element / field assignment constraints for the container
//! face (`xs[i] = e`, `o.x = e`), split from `container_walk.rs`.

use super::{Analysis, Scope, SlotKeyId};
use crate::ast::{Expr, ExprId};

impl<'a> Analysis<'a> {
    /// Element / field write through an Assign target (`xs[i] = e`,
    /// `o.x = e`). An untrackable index-assign receiver poisons every
    /// container query — conservative, never silent-wrong.
    pub(super) fn container_assign(&mut self, target: ExprId, value: ExprId, scope: &Scope) {
        let t = self.ast.get_expr(target).clone();
        match &t {
            Expr::Index { obj, .. } => match self.container_key_of(*obj, scope) {
                Some(rk) => {
                    self.mark_containerish(rk);
                    self.any_elem_escape(*obj, rk, value);
                    let ek = self.keys.elem(rk);
                    let w = self.flow(value, scope);
                    self.add_container_constraint(ek, w);
                    // A function value assigned into an element: same
                    // projection wiring as a `push` (638-13).
                    self.fn_value_flow(ek, value, scope);
                    self.seed_new_face(ek, value, false, scope);
                    if let Some(vk) = self.container_key_of(value, scope) {
                        self.uf.union(&self.keys, ek, vk);
                    }
                }
                None => self.container_poison = true,
            },
            Expr::Member { obj, name } => {
                // Growing `length` leaves holes that an in-bounds read
                // then lands on, and a number[] hole holds the F64
                // sentinel — seed like `delete xs[i]`. `length = 0`
                // only truncates.
                if name == "length"
                    && !matches!(self.ast.get_expr(value), Expr::Number(n) if *n == 0.0)
                {
                    self.seed_index_read_elem(*obj, scope, false);
                }
                if let Some(rk) = self.container_key_of(*obj, scope) {
                    self.mark_containerish(rk);
                    let fk = self.keys.field(rk, name);
                    if self.expr_types.get(&value) == Some(&crate::check::Type::Any)
                        && let Some(ann) = crate::ast_throw_info::class_field_ann(
                            self.ast,
                            self.expr_types,
                            *obj,
                            name,
                        )
                    {
                        self.any_object_seed(value, fk, &ann);
                    } else if let Some(ann) = self.member_field_ann(*obj, name, scope) {
                        self.any_member_seed(value, fk, &ann);
                    }
                    let w = self.flow(value, scope);
                    self.add_container_constraint(fk, w);
                    // F5 — fn value assigned into a field: same sig
                    // projection wiring as the struct-literal fill.
                    self.fn_value_flow(fk, value, scope);
                    self.seed_new_face(fk, value, false, scope);
                    if let Some(vk) = self.container_key_of(value, scope) {
                        self.uf.union(&self.keys, fk, vk);
                    }
                }
                self.feed_setter_value(*obj, name, value, scope);
            }
            _ => {}
        }
    }

    /// The `any` side of the argument `a` that the array method `name`
    /// writes into the receiver `obj` (container `recv`): a store into a
    /// typed scalar array escapes it (`any_elem_escape`), and a value
    /// appended to an annotated array is cast into its element type,
    /// maybe rebuilt (`any_object_seed`).
    pub(super) fn any_arg_write(
        &mut self,
        name: &str,
        obj: ExprId,
        recv: SlotKeyId,
        a: ExprId,
        scope: &Scope,
    ) {
        if matches!(
            name,
            "push" | "unshift" | "fill" | "splice" | "toSpliced" | "with"
        ) {
            self.any_elem_escape(obj, recv, a);
        }
        if matches!(name, "push" | "unshift")
            && self.expr_types.get(&a) == Some(&crate::check::Type::Any)
        {
            let ek = self.keys.elem(recv);
            for ann in self.pushed_elem_anns(obj, scope) {
                self.any_object_seed(a, ek, &ann);
            }
        }
    }

    /// An `any` value stored into an element of the array `recv`
    /// (container `rk`, maybe `null`) by an element store, `push`,
    /// `unshift`, `splice` or `fill` is stored as is (§10.4.2.4,
    /// §23.1.3), which a typed slot cannot hold (`boxes_any_into`, the
    /// same rule the checker admits the store by). The check driver
    /// retypes the bindings it can reach `any[]`; a store it leaves
    /// typed (through a parameter, a field, a call's result, an
    /// element) escapes the array's class, which then lowers with boxed
    /// slots as an array handed to an `any` slot does.
    pub(super) fn any_elem_escape(&mut self, recv: ExprId, rk: SlotKeyId, value: ExprId) {
        use crate::check::Type;
        let stored = match self.ast.get_expr(value) {
            Expr::Spread { expr } => match self.expr_types.get(expr) {
                Some(Type::Array(el)) => Some(&**el),
                t => t,
            },
            _ => self.expr_types.get(&value),
        };
        if stored != Some(&Type::Any) {
            return;
        }
        let el = match self.expr_types.get(&recv) {
            Some(Type::Array(el)) => el,
            Some(Type::Nullable(t, _)) => match &**t {
                Type::Array(el) => el,
                _ => return,
            },
            _ => return,
        };
        if crate::check_type_of_call_array_push_unshift::boxes_any_into(el) && !self.is_idle(value)
        {
            self.escape_only_seeds.push(rk);
        }
    }
}
