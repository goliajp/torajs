//! The fixed-arity function-typed param slot: a fn-expr literal passed
//! straight to `f: (this: E, s: string) => string` of a program-local
//! function; and the by-name FnDecl param table the slot census reads.

use super::super::fnexpr_this_names::ident_uses;
use super::super::{Expr, ExprId, Stmt};
use crate::ast::type_ann::fnsig::{has_rest, is_bare_fn, is_cls};
use std::collections::{HashMap, HashSet};

/// The fn-typed param slots of one census pass: the whole-arena use
/// scan runs once per param name, and only for a fn-expr literal at a
/// fixed-arity function-typed slot.
pub(super) struct FnSlots<'a> {
    fixed_arity: super::super::fnexpr_this_arraylit::FixedArityFnExprs<'a>,
    exprs: &'a [Expr],
    fn_expr_exprs: &'a HashSet<ExprId>,
    only_called: HashMap<&'a str, bool>,
}

impl<'a> FnSlots<'a> {
    pub(super) fn new(
        stmts: &'a [Stmt],
        exprs: &'a [Expr],
        fn_expr_exprs: &'a HashSet<ExprId>,
    ) -> Self {
        Self {
            fixed_arity: super::super::fnexpr_this_arraylit::FixedArityFnExprs::new(stmts),
            exprs,
            fn_expr_exprs,
            only_called: HashMap::new(),
        }
    }

    /// Does a literal at this argument position promote?
    ///
    /// The slot must be function-typed with a fixed arity, the literal
    /// must be fixed-arity too (the variadic reprs ride the boxed
    /// adapter, as on the array-literal element shape), and the param
    /// may only be CALLED: every `Ident(param)` in the arena is a direct
    /// callee (`f(x)`) or the receiver of a `.call` / `.apply` callee,
    /// and nothing constructs it (`new param()`). Both lanes test
    /// `FLAG_CLOSURE_RECV_FIRST` at run time. Any other use (passed on,
    /// stored, constructed, handed to an array method whose typed
    /// callback loop calls it natively) keeps the loud reject. The
    /// census reads names, not scopes, so a same-named binding
    /// elsewhere can only under-admit.
    pub(super) fn admits(&mut self, param: &'a str, ann: &str, arg: ExprId) -> bool {
        if !(is_bare_fn(ann) || is_cls(ann))
            || has_rest(ann)
            || !self.fixed_arity.admits(self.exprs, self.fn_expr_exprs, arg)
        {
            return false;
        }
        let exprs = self.exprs;
        *self
            .only_called
            .entry(param)
            .or_insert_with(|| only_called(exprs, param))
    }
}

fn only_called(exprs: &[Expr], name: &str) -> bool {
    let is_name = |e: ExprId| matches!(&exprs[e.0 as usize], Expr::Ident(n) if n == name);
    let mut called = HashSet::new();
    for e in exprs {
        match e {
            Expr::New { class_name, .. } if class_name == name => return false,
            Expr::Call { callee, .. } => match &exprs[callee.0 as usize] {
                Expr::Ident(_) if is_name(*callee) => {
                    called.insert(*callee);
                }
                Expr::Member { obj, name: m } if (m == "call" || m == "apply") && is_name(*obj) => {
                    called.insert(*obj);
                }
                _ => {}
            },
            _ => {}
        }
    }
    // no use at all is no proof: the body may read the slot under
    // another name
    let uses = ident_uses(exprs, name);
    !uses.is_empty() && uses.iter().all(|u| called.contains(u))
}

/// FnDecl type-params + params by name over the whole program (fn
/// bodies and blocks recurse). A second decl of the same name
/// poisons the entry to `None` — a by-name call cannot tell which
/// one runs.
pub(super) type FnSig<'a> = (&'a [String], &'a [super::super::Param]);

pub(super) fn collect_fn_decl_params<'a>(
    stmts: &'a [Stmt],
    out: &mut std::collections::HashMap<&'a str, Option<FnSig<'a>>>,
) {
    for s in stmts {
        match s {
            Stmt::FnDecl {
                name,
                type_params,
                params,
                body,
                ..
            } => {
                out.entry(name.as_str())
                    .and_modify(|e| *e = None)
                    .or_insert(Some((type_params.as_slice(), params.as_slice())));
                collect_fn_decl_params(body, out);
            }
            Stmt::Block(inner) | Stmt::Multi(inner) => collect_fn_decl_params(inner, out),
            _ => {}
        }
    }
}
