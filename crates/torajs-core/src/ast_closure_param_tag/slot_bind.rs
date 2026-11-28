//! The declaration each read names, resolved by scope for
//! [`crate::ast_closure_param_tag`], with what each declaration holds.
//! A fn value read out of a field or an element is a closure cell, and
//! so is the binding it initializes: a destructured param
//! `({ g }) => m(g)` is `let g = src.g`. Left out, `m`'s fn-typed param
//! kept the bare-pointer lane and called the cell's header (EXIT 138).
//!
//! Everything the pass asks of a read is asked of its declaration, not
//! its name: `const inc = o.inc` holding a number in one function must
//! not make a top-level `function inc` passed elsewhere read as a cell,
//! which would keep it from being wrapped into its forwarder at a
//! retagged param.

use crate::ast::{Ast, Expr, ExprId, Param, Stmt};
use crate::ast_closure_param_tag::decl_table::{DeclId, DeclKind, DeclTable, Scopes, Site};
use crate::ast_closure_param_tag::decl_table::{Frame, declare, declare_block};
use crate::ast_closure_param_tag::push_child_stmts;
use crate::ast_closure_param_tag::slot_walk::{Bound, Walk};
use std::collections::HashMap;

/// Which declaration each `Ident` read and assignment target names.
pub(crate) fn resolve(ast: &Ast) -> Scopes {
    let mut bodies: Vec<(&str, &[Stmt], &[Param])> = Vec::new();
    let mut lifted: HashMap<&str, &[Param]> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Closure { fn_name, .. } => Some((fn_name.as_str(), &[][..])),
            _ => None,
        })
        .collect();
    let mut padded: HashMap<&str, &[Param]> = HashMap::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl {
            name, params, body, ..
        } = s
        {
            bodies.push((name, body, params));
            if let Some(ps) = lifted.get_mut(name.as_str()) {
                *ps = params;
            }
            if ast.nested_fn_names.contains_key(name) {
                padded.insert(name, params);
            }
        }
        push_child_stmts(s, &mut stack);
    }
    let mut table = DeclTable::default();
    let mut top = Frame::new();
    let stmts: Vec<&Stmt> = ast.stmts.iter().collect();
    declare_block(ast, &mut table, &mut top, &stmts);
    hoisted_vars(ast, &mut table, &ast.stmts, &mut top);
    let mut w = Walk {
        ast,
        top,
        frames: Vec::new(),
        scopes: Scopes::new(table, ast.exprs.len()),
        inherited: HashMap::new(),
        lifted: &lifted,
        padded: &padded,
    };
    // a nested declaration or lifted closure inherits the names in
    // scope where it sits; that is only known once its parent is walked
    let mut inherited: HashMap<String, Frame> = HashMap::new();
    loop {
        w.scopes.restart();
        w.inherited = HashMap::new();
        w.frames = Vec::new();
        ast.stmts.iter().for_each(|s| w.stmt(s));
        for (name, body, params) in &bodies {
            w.frames = inherited.get(*name).cloned().into_iter().collect();
            let mut own = Frame::new();
            for (i, p) in params.iter().enumerate() {
                let n = name.to_string();
                let d = (
                    Site::Param(n.clone(), i),
                    DeclKind::Param(n, i),
                    param_bound(p),
                );
                declare(&mut w.scopes.table, &mut own, &p.name, d);
            }
            hoisted_vars(ast, &mut w.scopes.table, body, &mut own);
            w.frames.push(own);
            // a lifted closure's defaults are read where the closure
            // sits, a lifted nested declaration's where it is called
            if !lifted.contains_key(name) && !padded.contains_key(name) {
                w.defaults(params);
            }
            w.block(body);
        }
        if w.inherited == inherited {
            let mut scopes = w.scopes;
            scopes.lifts = arrow_lets(ast, &scopes, &lifted);
            return scopes;
        }
        inherited = std::mem::take(&mut w.inherited);
    }
}

/// The lets bound to an arrow: the declaration lifted out of it, and
/// how many synthetic params (`__env`, `__this`) lead its own.
fn arrow_lets(
    ast: &Ast,
    scopes: &Scopes,
    lifted: &HashMap<&str, &[Param]>,
) -> HashMap<DeclId, (String, usize)> {
    let mut out = HashMap::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl { init, .. } = s
            && let Expr::Closure { fn_name, .. } = ast.get_expr(*init)
            && let Some(params) = lifted.get(fn_name.as_str())
            && let Some(d) = scopes.at(&Site::Let(*init))
        {
            let synthetic = |p: &&Param| p.name == "__env" || p.name == "__this";
            let shift = params.iter().take_while(synthetic).count();
            out.insert(d, (fn_name.clone(), shift));
        }
        push_child_stmts(s, &mut stack);
    }
    out
}

/// What a declaration with this annotation and initializer holds.
pub(crate) fn bound_of(ast: &Ast, type_ann: &Option<String>, init: ExprId) -> Bound {
    let ann = type_ann.as_deref();
    let slot_read = ann.is_none_or(crate::ast_collect_fn_closure_init::is_fn_slot_ann)
        && crate::ast_closure_param_tag_member::passthrough_leaves(ast, init)
            .iter()
            .any(|&l| matches!(ast.get_expr(l), Expr::Member { .. } | Expr::Index { .. }));
    if slot_read {
        Bound::SlotRead
    } else if ann.is_some_and(crate::ast::is_fn_arr_ann) {
        Bound::FnElems
    } else {
        Bound::Other
    }
}

pub(crate) fn param_bound(p: &Param) -> Bound {
    match p.type_ann.as_deref() {
        Some(a) if crate::ast::is_fn_arr_ann(a) => Bound::FnElems,
        _ => Bound::Other,
    }
}

/// A body's `var` bindings, hoisted to its own frame.
fn hoisted_vars(ast: &Ast, table: &mut DeclTable, body: &[Stmt], out: &mut Frame) {
    let mut stack: Vec<&Stmt> = body.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::FnDecl { .. } => continue,
            Stmt::LetDecl {
                name,
                init,
                type_ann,
                is_var: true,
                ..
            } => {
                let b = bound_of(ast, type_ann, *init);
                declare(
                    table,
                    out,
                    name,
                    (Site::Let(*init), DeclKind::Let(*init), b),
                );
            }
            _ => {}
        }
        push_child_stmts(s, &mut stack);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::lift_arrow_fns;
    use crate::lexer::tokenize;
    use crate::parser::parse;
    use std::collections::HashSet;

    /// Every `Ident` read of a binding whose initializer is (or chooses
    /// among) member or index reads and whose annotation, if any, is a
    /// fn type.
    fn slot_bound_reads(ast: &Ast) -> HashSet<ExprId> {
        let scopes = resolve(ast);
        let reads = (0..ast.exprs.len() as u32).map(ExprId);
        reads.filter(|e| scopes.slot_read(*e)).collect()
    }

    const PRE: &str = "type F = (x: number) => number;\n\
                       function m(f: F): number { return f(1); }\n";

    /// How many of the slot-bound reads name `n`.
    fn bound_reads_of(src: &str, n: &str) -> usize {
        let src = format!("{PRE}{src}");
        let toks = tokenize(&src).expect("lex");
        let mut ast = parse(&src, &toks).expect("parse");
        crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        crate::ast::desugar_capturing_nested_fns(&mut ast);
        crate::ast::desugar_nested_fns(&mut ast);
        lift_arrow_fns(&mut ast);
        let reads = slot_bound_reads(&ast);
        let named = |e: &&ExprId| matches!(ast.get_expr(**e), Expr::Ident(i) if i == n);
        reads.iter().filter(named).count()
    }

    /// The declaration kinds every read of `n` resolves to.
    fn kinds_of(src: &str, n: &str) -> Vec<Option<DeclKind>> {
        let src = format!("{PRE}{src}");
        let toks = tokenize(&src).expect("lex");
        let mut ast = parse(&src, &toks).expect("parse");
        crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        crate::ast::desugar_capturing_nested_fns(&mut ast);
        crate::ast::desugar_nested_fns(&mut ast);
        lift_arrow_fns(&mut ast);
        let scopes = resolve(&ast);
        let reads = (0..ast.exprs.len() as u32).map(ExprId);
        let named = reads.filter(|e| matches!(ast.get_expr(*e), Expr::Ident(i) if i == n));
        let all = named.flat_map(|e| scopes.of(e).collect::<Vec<_>>());
        all.map(|d| d.map(|d| scopes.decl(d).kind.clone()))
            .collect()
    }

    #[test]
    fn same_name_resolves_by_scope() {
        let src = "function h(x: number) { return x / 2; }\n\
                   function other() { const h = (x: number) => x; return h(1); }\n\
                   function use(k: F = h) { return k(1); }\n\
                   const t = () => m(h);\n";
        let kinds = kinds_of(src, "h");
        let fns = kinds
            .iter()
            .filter(|k| matches!(k, Some(DeclKind::Fn(n)) if n == "h"));
        let lets = kinds.iter().filter(|k| matches!(k, Some(DeclKind::Let(_))));
        // the default and the lifted closure's read name the declaration
        assert_eq!((fns.count(), lets.count()), (2, 1), "{kinds:?}");
        let builtin = kinds_of("function use(k: F = isNaN) { return 1; }\n", "isNaN");
        assert_eq!(builtin, vec![None]);
    }

    #[test]
    fn exported_binding_is_in_scope() {
        let src = "const p = { g: (x: number) => x + 1 };\nexport const g = p.g;\nm(g);\n";
        assert_eq!(bound_reads_of(src, "g"), 1);
        let src = "const p = { g: (x: number) => x + 1 };\nexport const { g } = p;\nm(g);\n";
        assert_eq!(bound_reads_of(src, "g"), 1);
    }

    #[test]
    fn param_default_reads_the_binding() {
        let decl =
            "function o({ g }: { g: F }) { function t(h: F = g) { return m(h); } return t(); }\n";
        assert_eq!(bound_reads_of(decl, "g"), 1);
        let arrow = "const o = ({ g }: { g: F }) => ((h: F = g) => m(h))();\n";
        assert_eq!(bound_reads_of(arrow, "g"), 1);
        // the pasted default reads the caller's `g`, a plain function
        let shadowed = "const src = { g: (x: number) => x + 1 };\n\
                        const g = src.g;\n\
                        function twice(x: number) { return x * 2; }\n\
                        function o() { const g = twice; function t(h: F = g) { return m(h); } return t(); }\n";
        assert_eq!(bound_reads_of(shadowed, "g"), 0);
    }

    #[test]
    fn lifted_closure_sees_its_capture_not_the_top_level() {
        let src = "const src = { g: (x: number) => x + 1 };\n\
                   const g = src.g;\n\
                   function twice(x: number) { return x * 2; }\n\
                   function run() { const g = twice; const t = () => m(g); return t(); }\n\
                   m(g);\n";
        // only the top-level `m(g)`; the closure's `g` is `twice`
        assert_eq!(bound_reads_of(src, "g"), 1);
        let caught = "const src = { g: (x: number) => x + 1 };\n\
                      const g = src.g;\n\
                      const t = () => m(g);\n";
        assert_eq!(bound_reads_of(caught, "g"), 1);
    }

    #[test]
    fn for_of_over_fn_values_binds_a_cell() {
        let arr =
            "function each(fs: F[]) { let s = 0; for (const g of fs) s += m(g); return s; }\n";
        assert_eq!(bound_reads_of(arr, "g"), 1);
        let caught =
            "function each(fs: Array<F>) { for (const g of fs) { const t = () => m(g); t(); } }\n";
        assert_eq!(bound_reads_of(caught, "g"), 1);
        let nums =
            "function sum(xs: number[]) { let s = 0; for (const g of xs) s += g; return s; }\n";
        assert_eq!(bound_reads_of(nums, "g"), 0);
        let shadowed = "function each(fs: F[]) { { const fs = [1]; for (const g of fs) m(g); } }\n";
        assert_eq!(bound_reads_of(shadowed, "g"), 0);
    }
}
