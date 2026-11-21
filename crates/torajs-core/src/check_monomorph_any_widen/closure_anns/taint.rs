//! Which of a widened clone's closures took a type from the widened
//! parameters.
//!
//! A closure's seeded parameter takes its type from the position it is
//! handed to: the receiver of the method, the other arguments of the
//! call (`reduce`'s seed, a generic callee's type arguments), or the
//! declared parameter of a typed user function. Its inferred return is
//! read off its parameters and the bindings it captures. The clone
//! binds only the widened parameters as passed, so only what flows
//! from them changes: a binding whose initializer reads one, a position
//! whose receiver or arguments read one, a closure that captures one or
//! whose own parameters changed. Everything else keeps the type the
//! original inferred: `[1, 2].map(x => x * 2)`, or a closure handed to
//! a non-generic typed function, whose parameter the callee declares
//! whatever the clone passes beside it.
//!
//! The walk is by name over the clone's body and the closures it
//! builds, to a fixed point. A name declared in two places is tainted
//! in both, and a closure whose position the walk cannot place resets
//! every seeded slot: both only reset more than needed.

use std::collections::{HashMap, HashSet};

use crate::ast::desugar_async_sm_walk::visit_expr_children;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};

mod walk;
mod written_ret;
use walk::Walk;

/// What the clone resets on one closure: the seeded parameter
/// positions (counting the `__env` head) and whether the return
/// answers `any`; and the closure's signature once reset,
/// spelled `__fn(P|..)->(R)` like the desugar's own.
pub(super) struct Reset {
    pub(super) params: Vec<usize>,
    pub(super) ret: bool,
    pub(super) sig: String,
}

/// One closure the body builds, with what decides its resets.
struct Built<'a> {
    name: String,
    params: &'a [Param],
    return_type: Option<&'a str>,
    body: &'a [Stmt],
    captures: Vec<String>,
    seeded: Vec<usize>,
    /// The return was inferred and the body returns a value.
    ret_inferred: bool,
    /// The inferred return came from the position, not the body.
    ret_seeded: bool,
    /// The program wrote the return and the body returns a value.
    ret_written: bool,
    /// The positions it is handed to; a written binding annotation is
    /// a position that reads nothing.
    sites: Vec<Option<(ExprId, usize)>>,
}

/// The resets of every closure `body` builds, nested ones included,
/// by original closure name, when the parameters named `widened` of
/// `params` bind as passed.
pub(super) fn plan(
    ast: &Ast,
    params: &[Param],
    body: &[Stmt],
    widened: &[String],
) -> HashMap<String, Reset> {
    let mut walk = Walk::default();
    walk.params.extend(params.iter().map(|p| p.name.clone()));
    walk.scan(ast, body);
    let mut decls: Vec<(String, Decl<'_>)> = Vec::new();
    let mut i = 0;
    while i < walk.queue.len() {
        let name = walk.queue[i].clone();
        i += 1;
        let Some(decl) = lifted_decl(ast, &name) else {
            continue;
        };
        walk.params.extend(decl.0.iter().map(|p| p.name.clone()));
        walk.scan(ast, decl.3);
        decls.push((name, decl));
    }
    // every body is scanned before any closure reads its positions
    let closures: Vec<Built<'_>> = (decls.into_iter())
        .map(|(name, decl)| built(ast, name, decl, &walk))
        .collect();
    let mut tainted: HashSet<String> = widened.iter().cloned().collect();
    loop {
        let before = tainted.len();
        for b in &walk.bindings {
            if !tainted.contains(&b.name)
                && (b.always
                    || b.from.iter().any(|&e| mentions(ast, e, None, &tainted))
                    || b.from_names.iter().any(|n| tainted.contains(n)))
            {
                tainted.insert(b.name.clone());
            }
        }
        for cl in &closures {
            let (params, ret) = reset_of(ast, cl, &tainted, &walk.params);
            if params.is_empty() && !ret {
                continue;
            }
            tainted.extend(params.iter().map(|&j| cl.params[j].name.clone()));
            tainted.insert(cl.name.clone());
        }
        if tainted.len() == before {
            break;
        }
    }
    let reset = |cl: &Built<'_>| {
        let (params, ret) = reset_of(ast, cl, &tainted, &walk.params);
        let sig = sig_of(cl, &params, ret);
        (cl.name.clone(), Reset { params, ret, sig })
    };
    closures.iter().map(reset).collect()
}

/// The signature closure `cl` has once `params` and, with `ret`, its
/// return answer `any`. An unwritten return of a body that
/// returns no value is `void`.
fn sig_of(cl: &Built<'_>, params: &[usize], ret: bool) -> String {
    let rty = match cl.return_type {
        _ if ret => kw::ANY,
        Some(r) => r,
        None if !crate::ast::body_has_value_return(cl.body) => kw::VOID,
        None => kw::ANY,
    };
    let anns: Vec<&str> = type_slots(&cl.name, cl.params)
        .into_iter()
        .map(|j| {
            let p = &cl.params[j];
            match &p.type_ann {
                _ if params.contains(&j) && p.is_rest => kw::ANY_ARRAY,
                _ if params.contains(&j) => kw::ANY,
                Some(a) => a.as_str(),
                None => kw::ANY,
            }
        })
        .collect();
    crate::ast::type_ann::fnsig::fn_type_ann("__fn", &anns.join("|"), rty)
}

/// The declaration's parameter positions in the order its signature
/// lists them: past the `__env` head, and past a hidden argv slot.
pub(super) fn type_slots(name: &str, params: &[Param]) -> Vec<usize> {
    let head = usize::from(params.first().is_some_and(|p| p.name == "__env"));
    let hidden = crate::check_stmt_fn_decl::argv_slot_hidden(name, &params[head..]);
    (head..params.len())
        .filter(|&j| params[j].name != "__torajs_argv" || !hidden)
        .collect()
}

/// The seeded positions `cl` resets, and whether its return answers
/// `any`: an inferred one read off a tainted name, a written one the
/// body no longer returns once the positions reset.
fn reset_of(
    ast: &Ast,
    cl: &Built<'_>,
    tainted: &HashSet<String>,
    params: &HashSet<String>,
) -> (Vec<usize>, bool) {
    // a closure whose position the walk did not find resets every
    // seeded slot
    let placed_clean = !cl.sites.is_empty()
        && cl
            .sites
            .iter()
            .all(|s| s.is_none_or(|(call, k)| !site_reads(ast, call, k, tainted, params)));
    let params_reset = if placed_clean {
        Vec::new()
    } else {
        cl.seeded.clone()
    };
    let reads_tainted = !params_reset.is_empty() || cl.captures.iter().any(|c| tainted.contains(c));
    let ret = (cl.ret_inferred && (reads_tainted || (cl.ret_seeded && !placed_clean)))
        || (cl.ret_written
            && reads_tainted
            && !(cl.return_type)
                .is_some_and(|w| written_ret::kept(ast, cl.params, &params_reset, cl.body, w)));
    (params_reset, ret)
}

/// Whether argument `k` of call `call` takes a type that reads a
/// tainted name. A typed user function declares the parameter itself
/// unless it is generic, where the other arguments bind its type
/// parameters; a parameter of the clone or of a closure it builds is a
/// callee whose type is its own annotation.
fn site_reads(
    ast: &Ast,
    call: ExprId,
    k: usize,
    tainted: &HashSet<String>,
    params: &HashSet<String>,
) -> bool {
    let (callee, args) = match ast.get_expr(call) {
        Expr::Call { callee, args }
        | Expr::OptCall { callee, args }
        | Expr::NewDynamic { callee, args } => (Some(*callee), args),
        Expr::New { args, .. } | Expr::Super { args } => (None, args),
        _ => return true,
    };
    let others = args.iter().enumerate().any(|(i, &a)| {
        let skip = (i == k).then(|| closure_root(ast, a)).flatten();
        mentions(ast, a, skip, tainted)
    });
    let Some(callee) = callee else {
        return others;
    };
    match ast.get_expr(callee) {
        Expr::Member { obj, .. } | Expr::OptChain { obj, .. } => {
            others || mentions(ast, *obj, None, tainted)
        }
        Expr::Ident(f) if tainted.contains(f) => true,
        Expr::Ident(f) => others && !declares_own_params(ast, f, params),
        _ => others || mentions(ast, callee, None, tainted),
    }
}

/// `f` types a closure argument from its own declaration whatever the
/// other arguments are: a non-generic top-level function that is not
/// the promise executor helper, or a parameter.
fn declares_own_params(ast: &Ast, f: &str, params: &HashSet<String>) -> bool {
    if params.contains(f) {
        return true;
    }
    if crate::ast_desugar_builtin_new::promise::context::executor_helper(f).is_some() {
        return false;
    }
    ast.stmts.iter().any(|s| {
        matches!(s, Stmt::FnDecl { name, type_params, .. }
            if name == f && type_params.is_empty())
    })
}

/// Whether `e` reads a tainted name, not counting the subtree `skip`.
fn mentions(ast: &Ast, e: ExprId, skip: Option<ExprId>, tainted: &HashSet<String>) -> bool {
    if Some(e) == skip {
        return false;
    }
    match ast.get_expr(e) {
        Expr::Ident(n) => return tainted.contains(n),
        Expr::Closure { fn_name, captures } => {
            return tainted.contains(fn_name) || captures.iter().any(|c| tainted.contains(c));
        }
        // an unlifted body is not walked: read it as reading anything
        Expr::ArrowFn { .. } => return true,
        Expr::This => return tainted.contains("__this"),
        // the shared child walk stops at the left side
        Expr::InstanceOf { rhs, .. } if mentions(ast, *rhs, skip, tainted) => return true,
        _ => {}
    }
    let mut hit = false;
    visit_expr_children(ast, e, &mut |c| {
        hit = hit || mentions(ast, c, skip, tainted)
    });
    hit
}

/// The lifted closure an argument is, in either post-lift shape, or
/// the last operand of a comma expression.
fn closure_root(ast: &Ast, e: ExprId) -> Option<ExprId> {
    match ast.get_expr(e) {
        Expr::Closure { .. } => Some(e),
        Expr::Ident(n) if n.starts_with("__closure_") => Some(e),
        Expr::Sequence { right, .. } => closure_root(ast, *right),
        _ => None,
    }
}

fn closure_name(ast: &Ast, e: ExprId) -> Option<&str> {
    match ast.get_expr(closure_root(ast, e)?) {
        Expr::Closure { fn_name, .. } => Some(fn_name),
        Expr::Ident(n) => Some(n),
        _ => None,
    }
}

type Decl<'a> = (&'a [Param], Option<&'a str>, crate::lexer::Span, &'a [Stmt]);

fn lifted_decl<'a>(ast: &'a Ast, name: &str) -> Option<Decl<'a>> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name: n,
            params,
            return_type,
            span,
            body,
            ..
        } if n == name && params.first().is_some_and(|p| p.name == "__env") => Some((
            params.as_slice(),
            return_type.as_deref(),
            *span,
            body.as_slice(),
        )),
        _ => None,
    })
}

fn built<'a>(ast: &Ast, name: String, decl: Decl<'a>, walk: &Walk) -> Built<'a> {
    let (params, return_type, span, body) = decl;
    let typed_value_ret = return_type.is_some_and(|r| !kw::is_any(r) && r != kw::VOID)
        && crate::ast::body_has_value_return(body);
    let written = ast.fn_ret_written(&name, span);
    Built {
        params,
        return_type,
        body,
        captures: walk.captures.get(&name).cloned().unwrap_or_default(),
        seeded: ast
            .inferred_closure_params
            .get(&name)
            .cloned()
            .unwrap_or_default(),
        ret_inferred: typed_value_ret && !written,
        ret_written: typed_value_ret && written,
        ret_seeded: ast.contextual_ret_fns.contains(&name),
        sites: walk.sites.get(&name).cloned().unwrap_or_default(),
        name,
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::{Ast, Stmt};

    /// What the closures function `f` of `src` builds reset once its
    /// first parameter widens, as (reset positions, return), leaving
    /// out the closures that reset nothing. Every closure's return
    /// reads as inferred `number`.
    fn resets(src: &str) -> Vec<(Vec<usize>, bool)> {
        let tokens = crate::lexer::tokenize(src).expect("lex");
        let mut ast: Ast = crate::parser::parse(src, &tokens).expect("parse");
        crate::ast::lift_arrow_fns(&mut ast);
        crate::ast::infer_anonymous_closure_params(&mut ast);
        // the return sniff runs later in the pipeline: stand in for it
        for s in ast.stmts.iter_mut() {
            if let Stmt::FnDecl {
                params,
                return_type,
                ..
            } = s
                && params.first().is_some_and(|p| p.name == "__env")
                && return_type.is_none()
            {
                *return_type = Some("number".to_string());
            }
        }
        let (params, body) = (ast.stmts.iter())
            .find_map(|s| match s {
                Stmt::FnDecl {
                    name, params, body, ..
                } if name == "f" => Some((params, body)),
                _ => None,
            })
            .expect("f");
        let widened = vec![params[0].name.clone()];
        let mut out: Vec<(Vec<usize>, bool)> = super::plan(&ast, params, body, &widened)
            .into_values()
            .filter(|r| !r.params.is_empty() || r.ret)
            .map(|r| (r.params, r.ret))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn a_position_read_off_the_widened_parameter_resets() {
        let r = resets("function f(xs: number[]) { return xs.map(x => x * 2); }");
        assert_eq!(r, vec![(vec![1], true)]);
        let derived = "function f(xs: number[]) { return xs.slice().map(x => x); }";
        assert_eq!(resets(derived), vec![(vec![1], true)]);
        let seed = "function f(xs: number[]) { return [1].reduce((s, x) => s + x, xs[0]); }";
        assert_eq!(resets(seed).len(), 1);
    }

    #[test]
    fn a_position_read_off_anything_else_keeps_its_types() {
        let lit = "function f(xs: number[]) { return [1, 2].map(x => x * 2).join() + xs[0]; }";
        assert_eq!(resets(lit), vec![]);
        let typed = "function apply(cb: (n: number) => number, v: number): number { return cb(v); }\n\
                     function f(xs: number[]) { return apply(x => x + 1, xs[0]); }";
        assert_eq!(resets(typed), vec![]);
    }

    #[test]
    fn a_closure_reading_a_reset_name_answers_any() {
        let capture = "function f(xs: number[]) { const g = () => xs[0]; return g(); }";
        assert_eq!(resets(capture), vec![(vec![], true)]);
        // the outer parameter resets; the inner one is seeded by a literal
        // and keeps its type, but returns what it captured
        let nested = "function f(xs: number[]) { return xs.map(x => [1].map(y => x + y)[0]); }";
        assert_eq!(resets(nested), vec![(vec![], true), (vec![1], true)]);
    }

    #[test]
    fn a_written_return_the_reset_body_no_longer_returns_answers_any() {
        let id = "function f(xs: number[]) { return xs.map((x): number => x); }";
        assert_eq!(resets(id), vec![(vec![1], true)]);
        let constant = "function f(xs: number[]) { return xs.map((x): number => 1); }";
        assert_eq!(resets(constant), vec![(vec![1], false)]);
        let capture = "function f(xs: number[]) { const g = (): number => xs[0]; return g(); }";
        assert_eq!(resets(capture), vec![(vec![], true)]);
        let lit = "function f(xs: number[]) { return [1].map((x): number => x).join() + xs[0]; }";
        assert_eq!(resets(lit), vec![]);
        // arithmetic past a number answers a Number or throws, whatever x is
        let product = "function f(xs: number[]) { return xs.map((x): number => x * 2); }";
        assert_eq!(resets(product), vec![(vec![1], false)]);
        let concat = "function f(xs: number[]) { return xs.map((x): number => x + 1); }";
        assert_eq!(resets(concat), vec![(vec![1], true)]);
    }
}
