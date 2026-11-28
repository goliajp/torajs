//! The signature an expression of another shape than a name is called
//! with: `pick()(1, cb)` reads what `pick` returns, `a[0](cb)` the
//! element type of `a`, `(c ? f : g)(cb)` what both arms agree on.
//! Only what the program writes is read; a return the body only
//! implies is not a declaration the closure argument can be held to.

use super::{CallSite, CalleeSigs, MAX_DEPTH, Sig, face};
use crate::ast::desugar_with::walk::stmt_children_ref;
use crate::ast::infer_closure_lets::lifted_closure_name;
use crate::ast::infer_closure_params::{
    class_method, class_type, resolve_receiver_ann, written_on_class,
};
use crate::ast::type_ann::array::suffix_array_elem;
use crate::ast::written_call::written_member_call;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::num_width::{fn_type_canon, split_fn_type};

impl CalleeSigs {
    /// The signature a call through `e` is typed against.
    pub(super) fn of(&self, ast: &Ast, e: ExprId, at: CallSite<'_, '_>, depth: u32) -> Sig {
        if depth > MAX_DEPTH {
            return Sig::Unknown;
        }
        if let Some(f) = lifted_closure_name(ast, e) {
            let shift = self.shifts.get(&f).copied().unwrap_or(0);
            return Sig::Decl(f, shift);
        }
        match ast.get_expr(e) {
            Expr::Ident(n) => self.ident(ast, e, n, at, depth),
            Expr::As { ty_ann, .. } => face(ty_ann),
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => {
                let a = self.of(ast, *then_branch, at, depth + 1);
                if a == self.of(ast, *else_branch, at, depth + 1) {
                    a
                } else {
                    Sig::Unknown
                }
            }
            Expr::Call { callee, .. } => match written_member_call(ast, e) {
                Some(w) => match w.face {
                    Some(f) => self.ret(ast, face(f)),
                    None => self.method_ret(ast, (w.recv, w.method), at),
                },
                None => {
                    let callee = self.of(ast, *callee, at, depth + 1);
                    self.ret(ast, callee)
                }
            },
            Expr::Index { obj, .. } => {
                let anns = at.scopes.at(ast, at.call);
                let ann = resolve_receiver_ann(ast, *obj, anns, None);
                match ann.as_deref().and_then(suffix_array_elem) {
                    Some(elem) => face(elem),
                    None => Sig::Unknown,
                }
            }
            _ => Sig::Unknown,
        }
    }

    /// What a call answering to `sig` returns, as a signature.
    fn ret(&self, ast: &Ast, sig: Sig) -> Sig {
        match sig {
            Sig::Decl(name, _) => {
                // a type parameter is not in scope at the call, and an
                // async function settles a promise
                if self.type_params.contains_key(&name) || ast.async_fns.contains(&name) {
                    return Sig::Unknown;
                }
                match self.rets.get(&name) {
                    Some(r) => face(r),
                    None => self.arrow_return(ast, &name),
                }
            }
            Sig::Face(f) => {
                let ret = fn_type_canon(&f).and_then(|c| split_fn_type(&c).map(|(_, r)| face(r)));
                ret.unwrap_or(Sig::Unknown)
            }
            Sig::Unknown => Sig::Unknown,
        }
    }

    /// `recv.m()`: what the method `recv`'s class declares returns.
    fn method_ret(&self, ast: &Ast, (recv, m): (ExprId, &str), at: CallSite<'_, '_>) -> Sig {
        let anns = at.scopes.at(ast, at.call);
        let Some(ann) = resolve_receiver_ann(ast, recv, anns, None) else {
            return Sig::Unknown;
        };
        let Some(class) = class_type(ast, &ann) else {
            return Sig::Unknown;
        };
        if written_on_class(ast, at.scopes, class.name, m) {
            return Sig::Unknown;
        }
        let generic = (ast.class_type_params.get(class.name)).is_some_and(|t| !t.is_empty());
        match class_method(ast, &ann, m) {
            Some(cm) if cm.own_tps.is_empty() => match cm.ret {
                Some(r) => face(&r),
                None if !generic => self.arrow_return(ast, &cm.fn_name),
                None => Sig::Unknown,
            },
            _ => Sig::Unknown,
        }
    }

    /// A function whose return type is not written, and whose body's
    /// one return is an arrow writing every parameter's type: that
    /// arrow's declaration.
    fn arrow_return(&self, ast: &Ast, name: &str) -> Sig {
        let body = ast.stmts.iter().find_map(|s| match s {
            Stmt::FnDecl { name: n, body, .. } if n == name => Some(body),
            _ => None,
        });
        let Some(body) = body else {
            return Sig::Unknown;
        };
        let mut found = None;
        let mut stack: Vec<&Stmt> = body.iter().collect();
        while let Some(s) = stack.pop() {
            match s {
                Stmt::Return(Some(e)) if found.is_none() => found = Some(*e),
                Stmt::Return(Some(_)) => return Sig::Unknown,
                s => stack.extend(stmt_children_ref(s)),
            }
        }
        let Some(f) = found.and_then(|e| lifted_closure_name(ast, e)) else {
            return Sig::Unknown;
        };
        let written = ast.stmts.iter().any(|s| match s {
            Stmt::FnDecl { name, params, .. } if *name == f => (params.iter())
                .filter(|p| p.name != "__env" && p.name != "__this")
                .all(|p| p.type_ann.is_some()),
            _ => false,
        });
        if !written {
            return Sig::Unknown;
        }
        let shift = self.shifts.get(&f).copied().unwrap_or(0);
        Sig::Decl(f, shift)
    }
}
