//! The value entry of a static method or an async object-literal
//! method whose defaults the call site supplies.
//!
//! `C.s(4)` and `o.a()` through the declaration's own name are padded
//! at the call site, and the declaration keeps its declared parameter
//! types: a direct call runs exactly what it ran before. A read that
//! hands such a function on as a value (`const f = C.s`, the field an
//! async object-literal method is stored in) is a plain function value
//! with no static callee, so no call of it is ever padded and no
//! default would ever run (§10.2.11 evaluates it on every call that
//! leaves the argument undefined).
//!
//! Such a read takes a second entry instead, `__mval_<name>`: the same
//! parameters, each defaulted one optional, its body a call of the
//! declaration with every parameter passed on and each default the
//! declaration leaves on the pad bound in its place when the argument
//! is `undefined`, in parameter order (the declaration binds the ones
//! it moved into its own body itself, after these). A parameter keeps
//! its declared type; a defaulted one is `T | undefined` where that
//! slot holds `undefined` as it is (`number`, `boolean`), and `any`
//! otherwise, as the value of an instance method shows it. Only the
//! value reads pay for the guards. The entry is the declaration's
//! value: it reflects its name, its length and its flavor (a method,
//! an async function).
//!
//! An instance method needs none of this: its value is the prototype's
//! reified cell, whose boxed entry binds the defaults itself
//! (`check_type_of_member::value_face`).

use std::collections::{HashMap, HashSet};

use super::{Ast, Expr, ExprId, Stmt, guardable_default};
use crate::ast::Param;
use crate::ast::type_ann::kw;

/// The prefix of a value entry's name.
pub(crate) const VALUE_ENTRY: &str = "__mval_";

/// The declaration a value entry's name stands for, or the name itself
/// when it names no entry.
pub(crate) fn value_entry_target(n: &str) -> &str {
    n.strip_prefix(VALUE_ENTRY).unwrap_or(n)
}

/// The declaration an entry is minted for: its parameters, the ones
/// whose defaults the entry runs, its return annotation and its span.
type Target = (Vec<Param>, Vec<usize>, Option<String>, crate::lexer::Span);

/// Mint the value entry of every static method and async object-literal
/// method with a default left on the pad that some expression reads as
/// a value, and point each such read at it.
pub(super) fn mint_value_entries(
    ast: &mut Ast,
    global_fns: &[String],
    aliases: &super::Aliases,
    escapes: &super::Escapes,
) {
    let mut targets: HashMap<String, Target> = HashMap::new();
    for s in &ast.stmts {
        let Stmt::FnDecl {
            name,
            type_params,
            params,
            body,
            return_type,
            is_generator: false,
            span,
        } = s
        else {
            continue;
        };
        if !(name.starts_with("__sm_") || name.starts_with("__obj_async_method_"))
            || !type_params.is_empty()
            || params.iter().all(|p| p.default.is_none())
        {
            continue;
        }
        if let Some(pads) = pad_defaults(ast, name, (params, body), (global_fns, escapes), aliases)
        {
            let target = (params.clone(), pads, return_type.clone(), *span);
            targets.insert(name.clone(), target);
        }
    }
    if targets.is_empty() {
        return;
    }
    let mut reads = value_reads(ast, &targets);
    let mut names: Vec<String> = reads.keys().cloned().collect();
    names.sort();
    for name in names {
        let entry = format!("{VALUE_ENTRY}{name}");
        for read in reads.remove(&name).into_iter().flatten() {
            ast.exprs[read.0 as usize] = Expr::Ident(entry.clone());
        }
        let (params, pads, return_type, span) = targets.remove(&name).expect("a read target");
        let decl = entry_decl(ast, entry, &name, &params, &pads, return_type, span);
        ast.stmts.push(decl);
    }
}

/// Every read of a target other than as a call's callee, by target.
fn value_reads(ast: &Ast, targets: &HashMap<String, Target>) -> HashMap<String, Vec<ExprId>> {
    // a cast callee (`(C.s as any)(…)`) is still a call of the method
    let callees: HashSet<ExprId> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Call { callee, .. } | Expr::OptCall { callee, .. } => Some(peel_as(ast, *callee)),
            _ => None,
        })
        .collect();
    let mut reads: HashMap<String, Vec<ExprId>> = HashMap::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        let id = ExprId(i as u32);
        if let Expr::Ident(name) = e
            && targets.contains_key(name)
            && !callees.contains(&id)
        {
            reads.entry(name.clone()).or_default().push(id);
        }
    }
    reads
}

fn peel_as(ast: &Ast, e: ExprId) -> ExprId {
    match ast.get_expr(e) {
        Expr::As { expr, .. } => peel_as(ast, *expr),
        _ => e,
    }
}

/// The parameters whose defaults stay with the call site, or `None`
/// when the declaration needs no entry or the entry cannot forward to
/// it as it is. A default the default pass moves into the declaration's
/// own body already runs on every call, a value call's included, so
/// only a default left on the pad needs the entry. The entry passes on
/// neither a receiver nor an arguments object, so a declaration reading
/// either keeps its value as it is; and the entry of an async function
/// runs its guards before the call, where a throwing default would
/// throw instead of rejecting, so only a literal default may move there.
fn pad_defaults(
    ast: &Ast,
    name: &str,
    (params, body): (&[Param], &[Stmt]),
    (global_fns, escapes): (&[String], &super::Escapes),
    aliases: &super::Aliases,
) -> Option<Vec<usize>> {
    let moved: Vec<usize> = (super::collect_fn_conv(
        ast,
        name,
        params,
        body,
        (global_fns, &[][..], escapes),
        aliases,
    ))
    .into_iter()
    .map(|(pi, _, _)| pi)
    .collect();
    let async_fn = ast.async_fns.contains(name);
    // §10.2.11 binds defaults in parameter order: the entry's run before
    // the call, the declaration's own inside it
    let first_moved = moved.iter().min().copied().unwrap_or(usize::MAX);
    let mut pads = Vec::new();
    for (pi, p) in params.iter().enumerate() {
        if p.name.starts_with("__") {
            return None;
        }
        let Some(d) = p.default else {
            continue;
        };
        if moved.contains(&pi) || super::is_absent_default(ast, d) {
            continue;
        }
        if pi > first_moved {
            return None;
        }
        let prior: Vec<String> = params[..pi].iter().map(|q| q.name.clone()).collect();
        guardable_default(ast, p, global_fns, &prior)?;
        if async_fn && !is_literal(ast.get_expr(d)) {
            return None;
        }
        pads.push(pi);
    }
    let plain = !crate::ast::desugar_async_sm_this::reads_this(ast, body)
        && !crate::ast::arguments_object_walkers::body_has_any_arguments_touch(ast, body);
    (plain && !pads.is_empty()).then_some(pads)
}

fn is_literal(e: &Expr) -> bool {
    matches!(
        e,
        Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null | Expr::BigInt { .. }
    )
}

/// `function __mval_<name>(p: T | undefined = undefined, q: U, …, ...r: R[]) {
///   return <name>(p === undefined ? d : p, q, …, ...r);
/// }`, `d` the default of a parameter in `pads`
fn entry_decl(
    ast: &mut Ast,
    entry: String,
    target: &str,
    params: &[Param],
    pads: &[usize],
    return_type: Option<String>,
    span: crate::lexer::Span,
) -> Stmt {
    let mut cloner = crate::ast::clone_body::BodyCloner::new(ast);
    let dflts: Vec<Option<ExprId>> = (params.iter().enumerate())
        .map(|(pi, p)| p.default.filter(|_| pads.contains(&pi)))
        .map(|d| d.map(|d| cloner.clone_expr(d)))
        .collect();
    crate::ast::clone_body_tables::migrate(&mut cloner);
    let args: Vec<ExprId> = (params.iter().zip(dflts))
        .map(|(p, d)| guarded_arg(ast, p, d))
        .collect();
    let params: Vec<Param> = params.iter().map(|p| entry_param(ast, p)).collect();
    let callee = ast.add_expr(Expr::Ident(target.to_string()));
    let call = ast.add_expr(Expr::Call { callee, args });
    Stmt::FnDecl {
        name: entry,
        type_params: Vec::new(),
        params,
        return_type,
        body: vec![Stmt::Return(Some(call))],
        is_generator: false,
        span,
    }
}

/// The argument the entry passes for the target's parameter `p`: spread
/// for a rest, `p === undefined ? d : p` for one whose default `d` it
/// runs, `p` as it is otherwise.
fn guarded_arg(ast: &mut Ast, p: &Param, d: Option<ExprId>) -> ExprId {
    let read = ast.add_expr(Expr::Ident(p.name.clone()));
    match d {
        _ if p.is_rest => ast.add_expr(Expr::Spread { expr: read }),
        Some(d) => {
            let right = ast.add_expr(Expr::Ident("undefined".into()));
            let cond = ast.add_expr(Expr::BinOp {
                op: crate::ast::BinOp::Eq,
                left: read,
                right,
            });
            let mut else_branch = ast.add_expr(Expr::Ident(p.name.clone()));
            // the entry's slot is wider than the target's (`T | undefined`);
            // past the `undefined` test the value is the target's `T`
            if let Some(t) = p.type_ann.as_deref().filter(|t| !kw::is_any(t)) {
                else_branch = ast.add_expr(Expr::As {
                    expr: else_branch,
                    ty_ann: t.to_string(),
                });
            }
            ast.add_expr(Expr::Ternary {
                cond,
                then_branch: d,
                else_branch,
            })
        }
        None => read,
    }
}

/// The entry's copy of the declaration's parameter `p`: its declared
/// type, or, when it has a default, optional (bound to `undefined`) at
/// `T | undefined` where that slot holds `undefined` as it is and at
/// `any` otherwise.
fn entry_param(ast: &mut Ast, p: &Param) -> Param {
    if p.default.is_none() || p.is_rest {
        return Param {
            type_ann: p.type_ann.clone().or_else(|| Some(kw::any())),
            ..p.clone()
        };
    }
    let ann = match p.type_ann.as_deref() {
        Some(t) if crate::ast::type_ann::absent::nullable_inner_boxes(t) => {
            crate::ast::type_ann::nullish::spell_nullish(crate::check::Nullish::Undefined, t)
        }
        _ => kw::any(),
    };
    Param {
        name: p.name.clone(),
        type_ann: Some(ann),
        default: Some(ast.add_expr(Expr::Ident("undefined".into()))),
        is_rest: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl(ast: &mut Ast, name: &str, ann: Option<&str>) -> Stmt {
        let two = ast.add_expr(Expr::Number(2.0));
        Stmt::FnDecl {
            name: name.into(),
            type_params: Vec::new(),
            params: vec![Param {
                name: "x".into(),
                type_ann: ann.map(Into::into),
                default: Some(two),
                is_rest: false,
            }],
            return_type: None,
            body: Vec::new(),
            is_generator: false,
            span: crate::lexer::Span { start: 0, end: 0 },
        }
    }

    fn entry_of(ast: &Ast, name: &str) -> Option<Vec<Param>> {
        ast.stmts.iter().find_map(|s| match s {
            Stmt::FnDecl {
                name: n, params, ..
            } if n == name => Some(params.clone()),
            _ => None,
        })
    }

    fn reads(ast: &Ast, e: ExprId, name: &str) -> bool {
        matches!(ast.get_expr(e), Expr::Ident(n) if n == name)
    }

    #[test]
    fn a_static_read_as_a_value_takes_its_entry() {
        let mut ast = Ast::default();
        let d = decl(&mut ast, "__sm_C__s", Some("number"));
        ast.stmts.push(d);
        let read = ast.add_expr(Expr::Ident("__sm_C__s".into()));
        let esc = super::super::Escapes::of(&ast);
        mint_value_entries(&mut ast, &["__sm_C__s".into()], &Default::default(), &esc);
        assert!(reads(&ast, read, "__mval___sm_C__s"));
        let params = entry_of(&ast, "__mval___sm_C__s").expect("the entry");
        assert_eq!(params[0].type_ann.as_deref(), Some("__undef(number)"));
        assert!(params[0].default.is_some());
    }

    #[test]
    fn an_entry_keeps_the_declared_types() {
        let mut ast = Ast::default();
        let mut d = decl(&mut ast, "__sm_C__s", Some("number"));
        if let Stmt::FnDecl { params, .. } = &mut d {
            params.insert(
                0,
                Param {
                    name: "s".into(),
                    type_ann: Some("string".into()),
                    default: None,
                    is_rest: false,
                },
            );
        }
        ast.stmts.push(d);
        ast.add_expr(Expr::Ident("__sm_C__s".into()));
        let esc = super::super::Escapes::of(&ast);
        mint_value_entries(&mut ast, &["__sm_C__s".into()], &Default::default(), &esc);
        let params = entry_of(&ast, "__mval___sm_C__s").expect("the entry");
        assert_eq!(params[0].type_ann.as_deref(), Some("string"));
        assert!(params[0].default.is_none());
    }

    #[test]
    fn a_call_of_the_static_keeps_its_direct_callee() {
        let mut ast = Ast::default();
        let d = decl(&mut ast, "__sm_C__s", Some("number"));
        ast.stmts.push(d);
        let callee = ast.add_expr(Expr::Ident("__sm_C__s".into()));
        ast.add_expr(Expr::Call {
            callee,
            args: Vec::new(),
        });
        let read = ast.add_expr(Expr::Ident("__sm_C__s".into()));
        let cast = ast.add_expr(Expr::As {
            expr: read,
            ty_ann: "any".into(),
        });
        ast.add_expr(Expr::Call {
            callee: cast,
            args: Vec::new(),
        });
        let esc = super::super::Escapes::of(&ast);
        mint_value_entries(&mut ast, &["__sm_C__s".into()], &Default::default(), &esc);
        assert!(reads(&ast, callee, "__sm_C__s"));
        assert!(reads(&ast, read, "__sm_C__s"));
        assert!(entry_of(&ast, "__mval___sm_C__s").is_none());
    }

    #[test]
    fn a_default_the_body_runs_itself_needs_no_entry() {
        // an unannotated literal default moves into the body
        let mut ast = Ast::default();
        let d = decl(&mut ast, "__sm_C__s", None);
        ast.stmts.push(d);
        let read = ast.add_expr(Expr::Ident("__sm_C__s".into()));
        let esc = super::super::Escapes::of(&ast);
        mint_value_entries(&mut ast, &["__sm_C__s".into()], &Default::default(), &esc);
        assert!(reads(&ast, read, "__sm_C__s"));
        assert!(entry_of(&ast, "__mval___sm_C__s").is_none());
    }

    #[test]
    fn a_plain_function_is_not_a_target() {
        let mut ast = Ast::default();
        let d = decl(&mut ast, "f", Some("number"));
        ast.stmts.push(d);
        let read = ast.add_expr(Expr::Ident("f".into()));
        let esc = super::super::Escapes::of(&ast);
        mint_value_entries(&mut ast, &["f".into()], &Default::default(), &esc);
        assert!(reads(&ast, read, "f"));
        assert!(entry_of(&ast, "__mval_f").is_none());
    }
}
