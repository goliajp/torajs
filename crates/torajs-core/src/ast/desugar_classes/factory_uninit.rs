//! A factory's seed for a `number` or `string` field nothing has
//! written yet.
//!
//! A field declared with no initializer (`a: number`, `a!: number`) is
//! defined by §7.3.33 DefineField with the value `undefined`, and keeps
//! it until something stores into it. The factory seeds every declared
//! field with its type's zero (`default_init_for_type`), so such a
//! field read `0` / `""` where the language answers `undefined`. The
//! seed takes the annotation's undefined sentinel instead
//! (`UNDEF_SLOT_MARKER`): the F64 sentinel for a `number` slot, the
//! immortal undefined cell for a `string` one. The sentinel field
//! censuses pick the seed up by name (`undef_f64_fields`), so the reads
//! of those fields tell `undefined` from a number or a string, and the
//! slot keeps its type.
//!
//! A field the constructor's leading run stores before the instance
//! can be seen (`fresh_this`), directly or through the `super(...)`
//! call that starts a derived constructor, never shows its seed: it
//! keeps the zero, and its reads stay a plain load.

use crate::ast::type_ann::kw;
use std::collections::{HashMap, HashSet};

use crate::ast::fresh_this::{fresh_this_writes, mentions_this};
use crate::ast::{Ast, Expr, ExprId, Param, PropKey, Stmt, UNDEF_SLOT_MARKER};

pub(crate) fn seed_unwritten_fields_undefined(ast: &mut Ast) {
    let seeds: Vec<(ExprId, &'static str)> = {
        let fns: HashMap<&str, (&[Param], &[Stmt])> = (ast.stmts.iter())
            .filter_map(|s| match s {
                Stmt::FnDecl {
                    name, params, body, ..
                } => Some((name.as_str(), (params.as_slice(), body.as_slice()))),
                _ => None,
            })
            .collect();
        let anns: HashMap<&str, &[(PropKey, String)]> = (ast.stmts.iter())
            .filter_map(|s| match s {
                Stmt::TypeDecl { name, fields, .. } => Some((name.as_str(), fields.as_slice())),
                _ => None,
            })
            .collect();
        let mut out = Vec::new();
        for (name, (_, body)) in &fns {
            let Some(cname) = name.strip_prefix("__new_") else {
                continue;
            };
            // a class the compiler writes (a generator's state, the
            // injected error hierarchy) seeds what its own machinery
            // reads
            if !ast.class_parents.contains_key(cname)
                || ast.eval_unit_classes.contains(cname)
                || !crate::ast::source_dunder_idents::is_program_binding(ast, cname)
                || ast.injected_error_classes.contains(cname)
            {
                continue;
            }
            let error_fields: Vec<&PropKey> = match crate::ast::class_reaches_error(ast, cname) {
                true => (ast.injected_error_classes.iter())
                    .filter_map(|c| anns.get(c.as_str()))
                    .flat_map(|fs| fs.iter().map(|(k, _)| k))
                    .collect(),
                false => Vec::new(),
            };
            let Some(fields) = seed_fields(ast, body) else {
                continue;
            };
            let Some(anns) = anns.get(cname) else {
                continue;
            };
            let written = factory_writes(ast, &fns, cname, body);
            for (k, e) in fields {
                let Some((_, ann)) = anns.iter().find(|(f, _)| f == k) else {
                    continue;
                };
                let zero = match (ann.as_str(), ast.get_expr(*e)) {
                    (kw::NUMBER, Expr::Number(n)) if *n == 0.0 => kw::NUMBER,
                    (kw::STRING, Expr::String(s)) if s.is_empty() => kw::STRING,
                    _ => continue,
                };
                if !written.contains(k.lossy().as_ref()) && !error_fields.contains(&k) {
                    out.push((*e, zero));
                }
            }
        }
        out
    };
    for (e, ann) in seeds {
        ast.exprs[e.0 as usize] = Expr::Ident(format!("{UNDEF_SLOT_MARKER}{ann}"));
    }
}

/// The fields of the literal a factory body seeds `__this` with.
fn seed_fields<'a>(ast: &'a Ast, body: &[Stmt]) -> Option<&'a [(PropKey, ExprId)]> {
    let lit = crate::ast::fresh_this::this_seed(body)?;
    match ast.get_expr(lit) {
        Expr::ObjectLit { fields } => Some(fields.as_slice()),
        _ => None,
    }
}

/// The fields the factory `__new_<cname>` has stored by the time the
/// instance can be seen: what its constructor, called right after the
/// seed, writes first. A factory that calls no constructor writes
/// nothing.
fn factory_writes(
    ast: &Ast,
    fns: &HashMap<&str, (&[Param], &[Stmt])>,
    cname: &str,
    body: &[Stmt],
) -> HashSet<String> {
    let at = body
        .iter()
        .position(|s| matches!(s, Stmt::LetDecl { name, .. } if name == "__this"));
    let calls_ctor = at
        .and_then(|i| body.get(i + 1))
        .is_some_and(|s| ctor_call(ast, s).is_some_and(|c| c == cname));
    if !calls_ctor {
        return HashSet::new();
    }
    ctor_writes(ast, fns, cname, &mut HashSet::new()).0
}

/// The fields `__cm_<cname>__ctor` stores before `this` can be seen:
/// its leading run (`fresh_this_writes`), and, for a derived class
/// whose body reaches `this` first through the `super(...)` call, the
/// parent constructor's own and the run after the call. The second
/// half of the answer says whether `this` stays unseen to the end of
/// the body: only then may a derived constructor count the writes it
/// makes after the call, since a parent that hands `this` on lets a
/// method read a field the derived class has not written yet.
fn ctor_writes(
    ast: &Ast,
    fns: &HashMap<&str, (&[Param], &[Stmt])>,
    cname: &str,
    seen: &mut HashSet<String>,
) -> (HashSet<String>, bool) {
    let ctor = format!("__cm_{cname}__ctor");
    let Some((params, body)) = fns.get(ctor.as_str()) else {
        return (HashSet::new(), false);
    };
    if !seen.insert(cname.to_string()) {
        return (HashSet::new(), false);
    }
    let Some(parent) = ast.class_parents.get(cname).and_then(|p| p.as_deref()) else {
        let fresh = fresh_this_writes(ast, &ctor, params, body);
        return (fresh.fields, unseen(ast, body));
    };
    // what runs ahead of `super(...)` (the directive prologue, a local)
    // cannot reach `this`, which is not bound yet
    let at = body.iter().position(|s| match s {
        Stmt::Expr(e) | Stmt::LetDecl { init: e, .. } => mentions_this(ast, *e),
        _ => true,
    });
    match at.map(|i| (i, ctor_call(ast, &body[i]))) {
        Some((i, Some(called))) if called == parent => {
            let (mut out, closed) = ctor_writes(ast, fns, parent, seen);
            if !closed {
                return (out, false);
            }
            let rest = &body[i + 1..];
            out.extend(fresh_this_writes(ast, &ctor, params, rest).fields);
            (out, unseen(ast, rest))
        }
        _ => (HashSet::new(), false),
    }
}

/// Whether no statement of `body` lets `this` be seen: each one leaves
/// it alone or stores a value that does not mention it into a field
/// no setter of the program is named after.
fn unseen(ast: &Ast, body: &[Stmt]) -> bool {
    let this = |e: &ExprId| matches!(ast.get_expr(*e), Expr::Ident(n) if n == "__this");
    let setter = |f: &str| ast.accessor_setters.keys().any(|(_, k)| k == f);
    body.iter().all(|s| match s {
        Stmt::Expr(e) => match ast.get_expr(*e) {
            Expr::Assign { target, value } if !mentions_this(ast, *value) => {
                match ast.get_expr(*target) {
                    Expr::Member { obj, name } => this(obj) && !setter(name),
                    _ => !mentions_this(ast, *target),
                }
            }
            _ => !mentions_this(ast, *e),
        },
        Stmt::LetDecl { init, .. } => !mentions_this(ast, *init),
        _ => false,
    })
}

/// The class whose constructor statement `s` calls, handing it `this`
/// first and nothing else that mentions it.
fn ctor_call<'a>(ast: &'a Ast, s: &Stmt) -> Option<&'a str> {
    let Stmt::Expr(call) = s else {
        return None;
    };
    let Expr::Call { callee, args } = ast.get_expr(*call) else {
        return None;
    };
    let Expr::Ident(f) = ast.get_expr(*callee) else {
        return None;
    };
    let cname = f.strip_prefix("__cm_")?.strip_suffix("__ctor")?;
    let (first, rest) = args.split_first()?;
    let this = |e: &ExprId| matches!(ast.get_expr(*e), Expr::Ident(n) if n == "__this");
    (this(first) && !rest.iter().any(|a| mentions_this(ast, *a))).then_some(cname)
}
