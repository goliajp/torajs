//! The positions [`super::Eval`] judges by the node they sit in: a
//! receiver argument, the object of a member, and a read or call
//! answering `any`.

use super::walk::{CALLEE, TARGET};
use super::{Bits, Eval, Pos};
use crate::ast::{Expr, ExprId, PropKey, literal_prop_key, mangle_key};
use crate::check::Type;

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
        let (obj, key) = match self.ast.get_expr(m) {
            Expr::Member { obj, name } | Expr::OptChain { obj, name } => {
                (*obj, Some(PropKey::from(name.as_str())))
            }
            Expr::Index { obj, index } | Expr::OptIndex { obj, index } => {
                (*obj, literal_prop_key(self.ast, *index))
            }
            _ => return false,
        };
        let Some(key) = key else {
            return self.w.flags[m.0 as usize] & CALLEE == 0;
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
}
