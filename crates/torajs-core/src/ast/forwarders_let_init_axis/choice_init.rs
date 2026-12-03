//! The let-init axis over a choice of functions: `const f = c ? g : h`
//! (or `(x, g)`, nested conditionals) at the top level, read from a
//! function body. A function declaration has no cell of its own, and
//! only a cell has a global home, so each declaration the choice can
//! answer is replaced by its forwarder cell, as the plain `const f = g`
//! init is. The binding then holds one of those cells, under the
//! spelling `ast_refs::cell_choice_fn_canon` gives them all.

use super::FnSigSnapshot;
use crate::ast::type_ann::{fnsig, marker};
use crate::ast::{Ast, Expr, ExprId, Param, Stmt, is_fn_like_ann};
use std::collections::HashMap;

/// A top-level choice binding the axis wraps: the binding, each
/// declaration leaf with the declaration it names, and whether those
/// take a rest parameter.
pub(crate) struct ChoiceWrap {
    pub(crate) binding: String,
    pub(crate) leaves: Vec<(ExprId, String)>,
    pub(crate) is_rest: bool,
}

/// The parameters and return each leaf was written with; `None` where
/// nothing was written.
struct WrittenSig {
    params: Vec<Option<String>>,
    ret: Option<String>,
    rest: bool,
}

/// The wrap for `s` when it is a top-level, non-`var` binding with no
/// annotation or a function-type one without a rest, read from a
/// function body (itself or through a `const` alias of it), whose init
/// is a conditional or a comma every leaf of which is a function
/// declaration, a lifted closure or a binding holding a function, at
/// least one a declaration, and no two leaves were written with
/// signatures that differ. An annotated one also needs every
/// declaration leaf written in full, spelling the annotation.
pub(crate) fn let_init_choice_wraps(
    ast: &Ast,
    s: &Stmt,
    binding_refs: &crate::ast_refs::ToplevelBindingRefs,
    fn_sigs: &FnSigSnapshot,
) -> Option<ChoiceWrap> {
    let Stmt::LetDecl {
        name,
        init,
        type_ann,
        is_var: false,
        ..
    } = s
    else {
        return None;
    };
    if !matches!(
        ast.get_expr(*init),
        Expr::Ternary { .. } | Expr::Sequence { .. }
    ) {
        return None;
    }
    let ann = type_ann.as_deref();
    if ann.is_some_and(|a| !is_fn_like_ann(a) || fnsig::has_rest(a)) {
        return None;
    }
    let mut leaves = Leaves::default();
    if !leaves.split(ast, fn_sigs, *init, 0) || leaves.decls.is_empty() {
        return None;
    }
    if !is_read(ast, binding_refs, name) {
        return None;
    }
    let is_rest = leaves.agreed_rest(ast, fn_sigs, ann)?;
    Some(ChoiceWrap {
        binding: name.clone(),
        is_rest,
        leaves: leaves.decls,
    })
}

/// How deep a choice, or a chain of bindings holding one, is followed.
const MAX_DEPTH: u8 = 8;

#[derive(Default)]
struct Leaves {
    decls: Vec<(ExprId, String)>,
    closures: Vec<String>,
}

impl Leaves {
    /// Whether the leaves take a rest parameter, when no two of them
    /// were written with signatures that differ and, under the
    /// annotation `ann`, every declaration leaf spells it in full;
    /// `None` otherwise.
    fn agreed_rest(&self, ast: &Ast, fn_sigs: &FnSigSnapshot, ann: Option<&str>) -> Option<bool> {
        let mut sigs: Vec<WrittenSig> = (self.decls.iter())
            .map(|(_, n)| written(&fn_sigs[n].0, fn_sigs[n].1.as_ref()))
            .collect();
        let decls = sigs.len();
        sigs.extend(self.closures.iter().filter_map(|n| closure_sig(ast, n)));
        let split = |(i, a): (usize, &WrittenSig)| sigs[i + 1..].iter().any(|b| differ(a, b));
        if sigs.iter().enumerate().any(split) {
            return None;
        }
        if let Some(a) = ann
            && !(sigs[..decls].iter()).all(|w| spelled(w).is_some_and(|c| c == a.trim()))
        {
            return None;
        }
        Some(sigs.first().is_some_and(|w| w.rest))
    }

    /// Collect the leaves of the choice `e`; `false` when one is not a
    /// function.
    fn split(&mut self, ast: &Ast, fn_sigs: &FnSigSnapshot, e: ExprId, depth: u8) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        match ast.get_expr(e) {
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => {
                self.split(ast, fn_sigs, *then_branch, depth + 1)
                    && self.split(ast, fn_sigs, *else_branch, depth + 1)
            }
            Expr::Sequence { right, .. } => self.split(ast, fn_sigs, *right, depth + 1),
            Expr::Ident(n) if is_decl(ast, fn_sigs, n) => {
                self.decls.push((e, n.clone()));
                true
            }
            Expr::Closure { fn_name, .. } if !ast.fnexpr_recv_fns.contains(fn_name) => {
                self.closures.push(fn_name.clone());
                true
            }
            Expr::Ident(n) => holds_fn(ast, fn_sigs, n, depth + 1),
            Expr::Index { obj, .. } => matches!(ast.get_expr(*obj), Expr::Array(_)),
            Expr::Member { obj, .. } => matches!(ast.get_expr(*obj), Expr::ObjectLit { .. }),
            _ => false,
        }
    }
}

/// A top-level function declaration no top-level binding shadows.
fn is_decl(ast: &Ast, fn_sigs: &FnSigSnapshot, n: &str) -> bool {
    fn_sigs.contains_key(n) && crate::ast_refs::unique_toplevel_binding(ast, n).is_none()
}

/// Whether the one top-level `let` / `const` named `n` holds a
/// function: written with a function type, or initialized with a
/// closure, a declaration, another such binding, or a choice of them.
fn holds_fn(ast: &Ast, fn_sigs: &FnSigSnapshot, n: &str, depth: u8) -> bool {
    let Some((init, ann)) = crate::ast_refs::unique_toplevel_binding(ast, n) else {
        return false;
    };
    if ann.is_some_and(is_fn_like_ann) {
        return true;
    }
    match ast.get_expr(init) {
        Expr::Ternary { .. }
        | Expr::Sequence { .. }
        | Expr::Ident(_)
        | Expr::UndefSlot(_)
        | Expr::Closure { .. } => Leaves::default().split(ast, fn_sigs, init, depth),
        _ => false,
    }
}

/// `name` is read from a function body, or a `const` alias chain
/// ending at it (`const g = f`) is.
fn is_read(ast: &Ast, binding_refs: &crate::ast_refs::ToplevelBindingRefs, name: &str) -> bool {
    if binding_refs.named_fn_refs.contains(name) {
        return true;
    }
    let mut source: HashMap<&str, &str> = HashMap::new();
    for s in crate::ast::toplevel_stmts_flat(ast) {
        if let Stmt::LetDecl {
            name: alias,
            init,
            is_var: false,
            ..
        } = s
            && let Expr::Ident(src) = ast.get_expr(*init)
        {
            source.insert(alias, src);
        }
    }
    (binding_refs.named_fn_refs.iter()).any(|r| {
        let mut n: &str = r;
        for _ in 0..MAX_DEPTH {
            match source.get(n) {
                Some(&src) if src == name => return true,
                Some(&src) => n = src,
                None => return false,
            }
        }
        false
    })
}

fn written(params: &[Param], ret: Option<&String>) -> WrittenSig {
    WrittenSig {
        params: params.iter().map(|p| p.type_ann.clone()).collect(),
        ret: ret.cloned(),
        rest: params.last().is_some_and(|p| p.is_rest),
    }
}

/// The written signature of a lifted closure, its env slot left out.
fn closure_sig(ast: &Ast, fn_name: &str) -> Option<WrittenSig> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name,
            params,
            return_type,
            ..
        } if name == fn_name => {
            let ps: Vec<Param> = (params.iter())
                .filter(|p| p.name != "__env")
                .cloned()
                .collect();
            Some(written(&ps, return_type.as_ref()))
        }
        _ => None,
    })
}

/// Two signatures that can be shown to differ from what was written:
/// a different parameter count or rest, or a parameter or the return
/// both wrote, differently.
fn differ(a: &WrittenSig, b: &WrittenSig) -> bool {
    let both =
        |x: &Option<String>, y: &Option<String>| matches!((x, y), (Some(x), Some(y)) if x != y);
    a.params.len() != b.params.len()
        || a.rest != b.rest
        || a.params.iter().zip(&b.params).any(|(x, y)| both(x, y))
        || both(&a.ret, &b.ret)
}

/// The function type a fully written signature spells, as a function
/// type annotation spells it.
fn spelled(w: &WrittenSig) -> Option<String> {
    let mut anns: Vec<String> = Vec::with_capacity(w.params.len());
    for (i, p) in w.params.iter().enumerate() {
        let a = p.clone()?;
        anns.push(if w.rest && i + 1 == w.params.len() {
            marker::rest(&a)
        } else {
            a
        });
    }
    Some(fnsig::fn_type_ann("__fn", &anns.join("|"), w.ret.as_ref()?))
}

#[cfg(test)]
mod tests;
