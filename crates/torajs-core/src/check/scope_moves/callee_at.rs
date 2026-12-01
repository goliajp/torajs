//! Which declaration the identifier a call names reads at the call.
//!
//! §9.4.2 resolves the name from the call outward: a parameter, a
//! `let` / `const`, a loop head or a capture of the name holds a value,
//! whatever top-level function shares it. A `const n = f` binding holds
//! what `f` read where the binding was declared, so that read is
//! resolved there, once, and recorded by the initializer
//! (`FaceSlots::const_fn_inits`); a call through `n` looks the record
//! up and never resolves `f` again at its own position. A capture frame
//! does not carry the binding's mutability, so mutability is judged
//! where the binding is declared and never read here.

use super::*;

/// What the identifier a call names reads at the call.
pub(crate) enum Callee {
    /// A top-level `const n = <closure>` binding whose lifted body the
    /// clone lane can stand in for.
    LiftedConst(String),
    /// A binding that can only hold the declared function named.
    ConstOf(String),
    /// A function value of these parameter types.
    Value(Vec<Type>),
    /// The top-level function declaration of that name.
    TopFn(String),
    /// Anything else.
    NotFn,
}

impl Checker {
    /// What the read of `n` at the current position reaches, for a call
    /// that names it.
    pub(crate) fn callee_at(&self, ast: &Ast, n: &str) -> Callee {
        if let Some(c) = crate::check_type_of_call::any_widen::lifted_closure_alias(self, ast, n) {
            return Callee::LiftedConst(c);
        }
        let local = self.scopes.iter().rev().find_map(|s| s.get(n));
        let init = match local {
            Some(info) => match info.decl {
                Some(FnSlot::Let(init)) => Some(init),
                _ => None,
            },
            None if self.face_slots.const_fn_names.contains(n) => {
                crate::ast_refs::unique_toplevel_binding(ast, n).map(|(init, _)| init)
            }
            None => None,
        };
        if let Some(held) = init.and_then(|init| self.face_slots.const_fn_inits.get(&init)) {
            return Callee::ConstOf(held.decl.clone());
        }
        let ty = match local {
            Some(info) => Some(&info.ty),
            None => match self.top_fn_read(ast, n) {
                Some(f) => return Callee::TopFn(f.to_string()),
                None => self.globals.get(n),
            },
        };
        match ty {
            Some(Type::Function(params, _)) => Callee::Value(params.clone()),
            _ => Callee::NotFn,
        }
    }

    /// Record the declared function an immutable, function-typed
    /// `const n = f` binds, as `f` reads here where the binding is
    /// declared: a top-level `function f`, or another such binding.
    pub(crate) fn record_const_fn_init(
        &mut self,
        ast: &Ast,
        name: &str,
        init: ExprId,
        mutable: bool,
        ty: &Type,
    ) {
        let Expr::Ident(f) = ast.get_expr(init) else {
            return;
        };
        if mutable || !matches!(ty, Type::Function(..)) {
            return;
        }
        let (decl, direct) = match self.callee_at(ast, f) {
            Callee::TopFn(g) => (g, true),
            Callee::ConstOf(g) => (g, false),
            _ => return,
        };
        let held = crate::ast::face_slots::ConstFnInit { decl, direct };
        self.face_slots.const_fn_inits.insert(init, held);
        self.face_slots.const_fn_names.insert(name.to_string());
    }
}
