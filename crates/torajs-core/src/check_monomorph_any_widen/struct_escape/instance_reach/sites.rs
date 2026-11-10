//! The positions [`super::Eval`] judges by the node they sit in: a
//! receiver argument, the object of a member, the operand `instanceof`
//! tests, and a read or call answering `any`.

use super::walk::{CALLEE, TARGET};
use super::{Bits, Eval, Pos};
use crate::ast::{Expr, ExprId, PropKey, literal_prop_key, mangle_key};
use crate::check::Type;
use crate::ssa_lower_instanceof::{literal_declares_has_instance, name_runs_operator};

impl Eval<'_> {
    /// A read or call answering `any` off a value holding an instance
    /// lets out what that value holds.
    pub(super) fn results(&mut self, e: ExprId) {
        let i = e.0 as usize;
        if self.w.pos[i] == Pos::Unseen {
            return;
        }
        let ast = self.ast;
        match ast.get_expr(e) {
            Expr::Call { callee, .. } | Expr::OptCall { callee, .. } => {
                if let Some(Type::Function(_, r)) = self.ty(*callee).cloned() {
                    let d = self.deep(&r);
                    if !d.within(&self.deep_of(e)) {
                        self.out.union(&d);
                    }
                }
            }
            Expr::Member { obj, .. }
            | Expr::OptChain { obj, .. }
            | Expr::Index { obj, .. }
            | Expr::OptIndex { obj, .. } => {
                if self.w.flags[i] & (CALLEE | TARGET) != 0
                    || !matches!(self.ty(e), None | Some(Type::Any))
                {
                    return;
                }
                let held = match self.ty(*obj).cloned() {
                    Some(Type::Array(el)) => self.deep(&el),
                    Some(Type::ClassRef(n)) if self.k.index.contains_key(n.as_str()) => {
                        let i = self.k.index[n.as_str()];
                        self.k.contents(i)
                    }
                    _ => self.deep_of(*obj),
                };
                self.out.union(&held);
            }
            _ => {}
        }
    }

    pub(super) fn recv_holds(&mut self, call: ExprId, d: &Bits) -> bool {
        let (c, ast) = (self.c, self.ast);
        let Expr::Call { callee, .. } = ast.get_expr(call) else {
            return false;
        };
        let Expr::Ident(f) = ast.get_expr(*callee) else {
            return false;
        };
        let f = self.retargets.get(&call).unwrap_or(f);
        match c.globals.get(f) {
            Some(Type::Function(ps, _)) => match ps.first() {
                Some(p) => d.within(&self.deep(p)),
                None => false,
            },
            _ => false,
        }
    }

    /// The object of member node `m`: read or written, or the receiver
    /// of a declared method.
    pub(super) fn obj_holds(&self, m: ExprId) -> bool {
        let (obj, key, index) = match self.ast.get_expr(m) {
            Expr::Member { obj, name } | Expr::OptChain { obj, name } => {
                (*obj, Some(PropKey::from(name.as_str())), None)
            }
            Expr::Index { obj, index } | Expr::OptIndex { obj, index } => {
                (*obj, literal_prop_key(self.ast, *index), Some(*index))
            }
            _ => return false,
        };
        let Some(key) = key else {
            // a computed key may spell `constructor` or `__proto__`;
            // a number key, an element and a write never hand the
            // class over
            let flags = self.w.flags[m.0 as usize];
            return flags & CALLEE == 0
                && (flags & TARGET != 0
                    || matches!(index.and_then(|i| self.ty(i)), Some(Type::Number))
                    || matches!(self.ty(obj), Some(Type::Array(_) | Type::Dict(..))));
        };
        if key == "__proto__" || key == "constructor" || key == "prototype" {
            return false;
        }
        if self.w.flags[m.0 as usize] & CALLEE == 0 {
            return true;
        }
        let class = match self.ty(obj) {
            Some(Type::ClassRef(n)) => n.as_str(),
            Some(Type::Nullable(t, _)) => match &**t {
                Type::ClassRef(n) => n.as_str(),
                _ => return false,
            },
            _ => return false,
        };
        let mangled = mangle_key(&key);
        let mut cur = Some(class);
        for _ in 0..=self.ast.class_parents.len() {
            let Some(c) = cur else { break };
            if self.c.globals.contains_key(&format!("__cm_{c}__{mangled}")) {
                return true;
            }
            cur = self.ast.class_parents.get(c).and_then(|p| p.as_deref());
        }
        false
    }

    /// The operand of `instanceof` node `t` stays out of `any` when the
    /// target is a class, or a builtin, no handler can answer for (a
    /// handler a class declares, an object literal writes, or a hook
    /// installs). A
    /// class's own cell is a name no local binding hides (`class_globals`
    /// leaves a hidden one as it is); a binding spelled like a builtin,
    /// in whatever scope, may be what the name resolves to there, and
    /// its value goes to the operator.
    pub(super) fn tested_holds(&mut self, t: ExprId) -> bool {
        let ast = self.ast;
        let Expr::InstanceOf { rhs, .. } = ast.get_expr(t) else {
            return false;
        };
        let Expr::Ident(n) = ast.get_expr(*rhs) else {
            return false;
        };
        let hook = self.c.proto_shadow.hook_written("hasInstance");
        if let Some(class) = n.strip_prefix("__class_") {
            return ast.class_parents.contains_key(class) && !name_runs_operator(ast, class, hook);
        }
        if self.w.binds_name(n) {
            return false;
        }
        let handlers = *self.handlers.get_or_insert_with(|| {
            hook || literal_declares_has_instance(ast)
                || (ast.class_parents.keys()).any(|c| name_runs_operator(ast, c, false))
        });
        !handlers
            && !ast.class_parents.contains_key(n.as_str())
            && !name_runs_operator(ast, n, false)
    }
}
