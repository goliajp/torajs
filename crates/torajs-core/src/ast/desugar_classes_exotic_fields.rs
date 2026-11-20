//! Declared instance fields of a class whose instances are exotic
//! builtin cells (`class M extends Map { x = 1 }`).
//!
//! The instance is the builtin's own cell, which has no field region.
//! Each field is defined on it as an own data property once `super(...)`
//! has returned (§7.3.34 InitializeInstanceElements), and that is a
//! definition, never a [[Set]] (§7.3.33 DefineField): `size = 5` over
//! Map's accessor makes an own data property. The cell's own
//! [[DefineOwnProperty]] decides what a definition does (§10.4.2.1 an
//! Array index grows `length`, §10.4.5.3 a TypedArray index out of
//! range throws).
//!
//! So the field initializers the parser spliced into the constructor
//! become `__torajs_field_define(this, key, init)` statements, a field
//! declared without an initializer is defined `undefined` at its place
//! in declaration order (`declare` fields define nothing), a private
//! field is added to the private store for objects the class did not
//! lay out (§7.3.32), and the fields leave the class layout. Their annotations stay in
//! `Ast::exotic_fields`, which the checker types member reads by and the
//! member lowering reads and writes them by name through.

use super::desugar_classes_super::ClassIndexEntry;
use super::hoist_gen_fn_exprs_self_write::is_field_init;
use super::private_brand::{FIELD_DEFINE, PUBLIC_FIELD_DEFINE};
use crate::ast::type_ann::kw;
use crate::ast::{Ast, ClassCtor, Expr, ExprId, PropKey, Stmt};
use std::collections::HashMap;
use std::ops::Range;

/// Whether `cname` declares an instance field with a computed key.
fn has_computed(ast: &Ast, cname: &str) -> bool {
    (ast.class_computed_instance_fields)
        .iter()
        .any(|(c, ..)| c == cname)
}

/// The initializers of a ctor the parser made only to hold them; the
/// builtin-heritage strip then gives the class its forwarding ctor.
pub(super) fn take_synth_inits(
    ast: &mut Ast,
    cname: &str,
    ctor: &mut Option<ClassCtor>,
) -> Option<Vec<Stmt>> {
    if !ast.field_init_synth_ctors.remove(cname) {
        return None;
    }
    ctor.take().map(|c| c.body)
}

/// Put the initializers of a directly exotic class past its `super(...)`
/// before the strip rewrites that call: after the forwarding ctor the
/// strip made (`forwarded`: the class wrote no constructor), or after
/// the user's top-level `super(...)` statement. A `super(...)` the user
/// wrote only inside a nested statement has no single place to put them
/// after.
pub(super) fn place_inits(
    ast: &mut Ast,
    cname: &str,
    has_fields: bool,
    (forwarded, inits): (bool, Option<Vec<Stmt>>),
    ctor: &mut Option<ClassCtor>,
) {
    if inits.is_none() && !has_fields && !has_computed(ast, cname) {
        return;
    }
    if forwarded {
        let c = ctor.get_or_insert_with(|| ClassCtor {
            params: Vec::new(),
            body: Vec::new(),
        });
        c.body.extend(inits.unwrap_or_default());
        (ast.ctor_field_init_end).insert(cname.to_string(), c.body.len());
        return;
    }
    let Some(c) = ctor.as_ref() else { return };
    match super_stmt(ast, &c.body) {
        Some(i) => {
            (ast.ctor_field_init_end)
                .entry(cname.to_string())
                .or_insert(i + 1);
        }
        None => refuse_nested_super(ast, cname),
    }
}

fn refuse_nested_super(ast: &mut Ast, cname: &str) {
    ast.class_errors.push(format!(
        "not yet supported: `{cname}` — instance fields on an exotic builtin subclass whose \
         constructor does not call `super(...)` as a statement of its own"
    ));
}

/// The first top-level `super(...)` statement of a ctor body.
fn super_stmt(ast: &Ast, body: &[Stmt]) -> Option<usize> {
    body.iter()
        .position(|s| matches!(s, Stmt::Expr(e) if matches!(ast.get_expr(*e), Expr::Super { .. })))
}

/// Define the declared fields of every class on an exotic chain.
pub(super) fn define_exotic_fields(ast: &mut Ast, class_index: &mut [ClassIndexEntry]) {
    if ast.exotic_parent.is_empty() {
        return;
    }
    // `Ast::class_parents` is filled only after this pass, so the chain
    // is walked over the index's own parents
    let parents: HashMap<String, Option<String>> = (class_index.iter())
        .map(|e| (e.1.clone(), e.3.clone()))
        .collect();
    let on_chain = |ast: &Ast, c: &str| {
        let mut cur = Some(c);
        for _ in 0..64 {
            let Some(c) = cur else { return false };
            if ast.exotic_parent.contains_key(c) {
                return true;
            }
            cur = parents.get(c).and_then(|p| p.as_deref());
        }
        false
    };
    for (_, cname, _, _, fields, _, ctor, .., decl_id) in class_index.iter_mut() {
        if !on_chain(ast, cname) || (fields.is_empty() && !has_computed(ast, cname)) {
            continue;
        }
        let c = ctor.get_or_insert_with(|| ClassCtor {
            params: Vec::new(),
            body: Vec::new(),
        });
        let direct = ast.exotic_parent.contains_key(cname.as_str());
        if !direct
            && ast.explicit_ctor_classes.contains(cname.as_str())
            && super_stmt(ast, &c.body).is_none()
        {
            refuse_nested_super(ast, cname);
            fields.clear();
            continue;
        }
        let declared = std::mem::take(fields);
        let initialized = define_in(ast, cname, (&declared, *decl_id), c);
        // a field defined `undefined` holds no value of its annotation
        // until something writes one, so a read of it stays `any`
        let typed = (declared.into_iter())
            .map(|(k, ann)| {
                let ann = if initialized.contains(&k) {
                    ann
                } else {
                    kw::any()
                };
                (k, ann)
            })
            .collect();
        ast.exotic_fields.insert(cname.clone(), typed);
    }
}

/// Where the initializers start: past the top-level `super(...)`; for a
/// directly exotic class, whose `super(...)` the strip already rewrote,
/// at the first of them, or where the strip recorded they go.
fn inits_start(ast: &Ast, cname: &str, body: &[Stmt]) -> usize {
    if let Some(i) = super_stmt(ast, body) {
        return i + 1;
    }
    if let Some(i) = body.iter().position(|s| is_init(ast, cname, s)) {
        return i - classes_before(body, i);
    }
    let head = super::sloppy_this_prologue::directive_prologue_len(body, &ast.exprs);
    (ast.ctor_field_init_end.get(cname).copied())
        .unwrap_or(head)
        .min(body.len())
}

/// A field initializer statement of `cname`: a recorded one, or the
/// keyed write of a computed-key field, whose initializer the parser
/// does not record, recognized by the key binding the class desugar
/// minted for it (`__ccmk_<class>_<n>`).
fn is_init(ast: &Ast, cname: &str, s: &Stmt) -> bool {
    if is_field_init(ast, s) {
        return true;
    }
    let Stmt::Expr(e) = s else { return false };
    let Expr::Assign { target, .. } = ast.get_expr(*e) else {
        return false;
    };
    let Expr::Index { index, .. } = ast.get_expr(*target) else {
        return false;
    };
    matches!(ast.get_expr(*index), Expr::Ident(n) if computed_entry(ast, cname, n).is_some())
}

/// The end of the initializer run starting at `start`.
fn init_run(ast: &Ast, cname: &str, body: &[Stmt], start: usize) -> Range<usize> {
    let mut end = start;
    while end < body.len() {
        let classes = (body[end..].iter())
            .take_while(|s| matches!(s, Stmt::ClassDecl { .. }))
            .count();
        match body.get(end + classes) {
            Some(s) if is_init(ast, cname, s) => end += classes + 1,
            _ => break,
        }
    }
    start..end
}

/// How many class declarations stand right in front of statement `i`
/// (an initializer's class expressions are declared there).
fn classes_before(body: &[Stmt], i: usize) -> usize {
    body[..i]
        .iter()
        .rev()
        .take_while(|s| matches!(s, Stmt::ClassDecl { .. }))
        .count()
}

/// Rewrite the initializers of `cname` into definitions and add one for
/// each field declared without an initializer, in declaration order.
fn define_in(
    ast: &mut Ast,
    cname: &str,
    (declared, decl_id): (&[(PropKey, String)], u32),
    c: &mut ClassCtor,
) -> Vec<PropKey> {
    let start = inits_start(ast, cname, &c.body);
    let mut run = init_run(ast, cname, &c.body, start);
    // each initializer statement and its place in declaration order:
    // field `j` ranks 2j + 1, a computed-key field declared right after
    // field `j` ranks 2j + 2 (0 when it leads)
    let mut ranked: Vec<(usize, usize)> = Vec::new();
    let mut named: Vec<PropKey> = Vec::new();
    for i in run.clone() {
        let Stmt::Expr(e) = &c.body[i] else { continue };
        let e = *e;
        let Expr::Assign { target, value } = ast.get_expr(e) else {
            continue;
        };
        let (target, value) = (*target, *value);
        let (key, rank) = match ast.get_expr(target).clone() {
            Expr::Member { name, .. } => {
                let k = PropKey::from(name.as_str());
                let rank = rank_of(declared, &k);
                named.push(k);
                (ast.add_expr(Expr::String(name.as_str().into())), rank)
            }
            Expr::Index { index, .. } => match ast.get_expr(index).clone() {
                Expr::String(w) => {
                    let k = PropKey::prefixed("", &w);
                    let rank = rank_of(declared, &k);
                    named.push(k);
                    (index, rank)
                }
                Expr::Ident(n) => (index, computed_rank(ast, cname, &n, declared)),
                _ => continue,
            },
            _ => continue,
        };
        ast.tombstone_expr(target);
        ast.exprs[e.0 as usize] = define_call(ast, key, value);
        record_root(ast, e);
        ranked.push((i, rank));
    }
    settle_add_markers(ast, (declared, run.clone()), c, (&mut ranked, &mut named));
    for (k, (f, _)) in declared.iter().enumerate() {
        if named.contains(f) || ast.field_modifiers.is_declared(decl_id, f) {
            continue;
        }
        let rank = 2 * k + 1;
        let at = match ranked.iter().find(|(_, r)| *r > rank) {
            Some(&(i, _)) => i - classes_before(&c.body, i).min(i - run.start),
            None => run.end,
        };
        let key = ast.add_expr(Expr::String(PropKey::prefixed("", f).into_wtf8buf()));
        let undef = ast.add_expr(Expr::Ident("undefined".into()));
        let call = define_call(ast, key, undef);
        let call = ast.add_expr(call);
        record_root(ast, call);
        c.body.insert(at, Stmt::Expr(call));
        for r in ranked.iter_mut().filter(|r| r.0 >= at) {
            r.0 += 1;
        }
        ranked.push((at, rank));
        ranked.sort_unstable();
        run.end += 1;
        if let Some(end) = ast.ctor_field_init_end.get_mut(cname)
            && at <= *end
        {
            *end += 1;
        }
    }
    named
}

/// The parser's "private field added here" markers among the
/// initializers (`__torajs_priv_field_add`): a field the initializers
/// already define has nothing left to add, and one declared without an
/// initializer is defined `undefined` right there (§7.3.34: in
/// declaration order, so an earlier `#d in this` answers false).
fn settle_add_markers(
    ast: &mut Ast,
    (declared, run): (&[(PropKey, String)], Range<usize>),
    c: &ClassCtor,
    (ranked, named): (&mut Vec<(usize, usize)>, &mut Vec<PropKey>),
) {
    for i in run {
        let Stmt::Expr(e) = &c.body[i] else { continue };
        let e = *e;
        let Some(name) = super::private_brand::field_add_name(ast, e) else {
            continue;
        };
        let k = PropKey::from(name.as_str());
        if named.contains(&k) {
            ast.exprs[e.0 as usize] = Expr::Ident("undefined".into());
            continue;
        }
        let key = ast.add_expr(Expr::String(name.as_str().into()));
        let undef = ast.add_expr(Expr::Ident("undefined".into()));
        ast.exprs[e.0 as usize] = define_call(ast, key, undef);
        ranked.push((i, rank_of(declared, &k)));
        named.push(k);
    }
    ranked.sort_unstable();
}

/// Field `k`'s place in declaration order (fields not declared by name
/// go last).
fn rank_of(declared: &[(PropKey, String)], k: &PropKey) -> usize {
    (declared.iter().position(|(f, _)| f == k)).map_or(usize::MAX, |j| 2 * j + 1)
}

/// The place in declaration order of the computed-key field whose key
/// binding is `key` (`__ccmk_<class>_<n>`), by the named field the parser
/// recorded it right after.
fn computed_rank(ast: &Ast, cname: &str, key: &str, declared: &[(PropKey, String)]) -> usize {
    match computed_entry(ast, cname, key) {
        Some((_, _, None)) => 0,
        Some((_, _, Some(after))) => rank_of(declared, after).saturating_add(1),
        None => usize::MAX,
    }
}

/// The parser's record of the computed-key field of `cname` whose key
/// binding is `key`.
fn computed_entry<'a>(
    ast: &'a Ast,
    cname: &str,
    key: &str,
) -> Option<&'a (String, String, Option<PropKey>)> {
    (ast.class_computed_instance_fields.iter()).find(|(c, sentinel, _)| {
        let n = sentinel
            .strip_prefix("__ccm_")
            .map(|r| r.trim_end_matches('_'));
        c == cname && n.is_some_and(|n| key == format!("__ccmk_{c}_{n}"))
    })
}

/// `__torajs_field_define(this, key, value)`, or for a private field
/// `__torajs_priv_field_define(this, "__priv_C__x", value)`: PrivateFieldAdd
/// into the store for objects the class did not lay out, which every
/// private read, write and `#x in o` consults.
fn define_call(ast: &mut Ast, key: ExprId, value: ExprId) -> Expr {
    let private = matches!(ast.get_expr(key), Expr::String(w) if w.starts_with("__priv_"));
    let name = if private {
        FIELD_DEFINE
    } else {
        PUBLIC_FIELD_DEFINE
    };
    let callee = ast.add_expr(Expr::Ident(name.into()));
    let this = ast.add_expr(Expr::This);
    Expr::Call {
        callee,
        args: vec![this, key, value],
    }
}

/// Record `e` as a field initializer statement (kept sorted).
fn record_root(ast: &mut Ast, e: ExprId) {
    let roots = &mut ast.class_field_init_roots;
    let at = roots.partition_point(|r| r.0 < e.0);
    roots.insert(at, e);
}

/// The annotation of the field `name` that `cname` or an ancestor on its
/// exotic chain declares.
pub(crate) fn field_ann<'a>(ast: &'a Ast, cname: &str, name: &str) -> Option<&'a str> {
    // a private field lives in the private store and reads through it
    if ast.exotic_fields.is_empty() || name.starts_with("__priv_") {
        return None;
    }
    let mut cur = cname;
    for _ in 0..64 {
        let fields = ast.exotic_fields.get(cur);
        if let Some((_, ann)) =
            fields.and_then(|f| f.iter().find(|(k, _)| k.as_str() == Some(name)))
        {
            return Some(ann);
        }
        cur = ast.class_parents.get(cur)?.as_deref()?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::hoist_gen_fn_exprs_self_write::ctor_field_inits;

    fn parse(src: &str) -> Ast {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        crate::parser::parse(src, &tokens).expect("parse")
    }

    fn desugared(src: &str) -> Ast {
        let mut ast = parse(src);
        crate::ast::desugar_classes(&mut ast);
        assert!(ast.class_errors.is_empty(), "{:?}", ast.class_errors);
        ast
    }

    fn ctor_body<'a>(ast: &'a Ast, name: &str) -> &'a [Stmt] {
        let found = ast.stmts.iter().find_map(|s| match s {
            Stmt::ClassDecl {
                name: n,
                ctor: Some(c),
                ..
            } if n == name => Some(c.body.as_slice()),
            Stmt::FnDecl { name: n, body, .. } if *n == format!("__cm_{name}__ctor") => {
                Some(body.as_slice())
            }
            _ => None,
        });
        found.expect("ctor")
    }

    /// The keys the run of field definitions in `body` defines, in order.
    fn defined_keys(ast: &Ast, body: &[Stmt]) -> Vec<String> {
        let run = ctor_field_inits(ast, body);
        (body[run].iter())
            .filter_map(|s| {
                let Stmt::Expr(e) = s else { return None };
                let Expr::Call { callee, args } = ast.get_expr(*e) else {
                    return None;
                };
                let Expr::Ident(n) = ast.get_expr(*callee) else {
                    return None;
                };
                if n != PUBLIC_FIELD_DEFINE {
                    return None;
                }
                match ast.get_expr(args[1]) {
                    Expr::String(w) => Some(w.to_string_lossy().into_owned()),
                    _ => Some("[computed]".into()),
                }
            })
            .collect()
    }

    #[test]
    fn a_base_class_run_is_unchanged() {
        let ast = parse("class B { a = 1; b = 2; constructor() { this.c = 3; } }\n");
        let body = ctor_body(&ast, "B");
        let run = ctor_field_inits(&ast, body);
        assert_eq!(run.len(), 2, "{run:?}");
        assert!(body[run].iter().all(|s| is_field_init(&ast, s)));
    }

    #[test]
    fn a_derived_class_run_starts_past_super() {
        let src =
            "class P {}\nclass Q extends P { a = 1; constructor() { super(); this.c = 3; } }\n";
        let ast = parse(src);
        let body = ctor_body(&ast, "Q");
        let run = ctor_field_inits(&ast, body);
        let sup = super_stmt(&ast, body).expect("super");
        assert_eq!(run, sup + 1..sup + 2);
    }

    #[test]
    fn exotic_fields_are_defined_in_declaration_order() {
        let src = "class M extends Map<number, number> {\n  a = 1;\n  b: any;\n  c = 2;\n  \
                   declare d: number;\n  g!: number;\n}\nnew M();\n";
        let ast = desugared(src);
        let body = ctor_body(&ast, "M");
        assert_eq!(defined_keys(&ast, body), ["a", "b", "c", "g"]);
        let fields = &ast.exotic_fields["M"];
        assert_eq!(fields.len(), 5);
        assert_eq!(fields[1].1, "any");
    }

    #[test]
    fn a_rewritten_super_still_bounds_the_run() {
        let src = "class M extends Map<number, number> {\n  x: number;\n  y = 2;\n  \
                   constructor() { super(); this.x = 5; }\n}\nnew M();\n";
        let ast = desugared(src);
        let body = ctor_body(&ast, "M");
        assert_eq!(defined_keys(&ast, body), ["x", "y"]);
        let run = ctor_field_inits(&ast, body);
        assert!(run.start > 0 && run.end < body.len(), "{run:?}");
    }

    #[test]
    fn a_super_in_a_branch_is_refused() {
        let src = "class M extends Map<number, number> {\n  x = 1;\n  \
                   constructor(n: number) { if (n) { super(); } else { super(); } }\n}\n";
        let mut ast = parse(src);
        crate::ast::desugar_classes(&mut ast);
        assert_eq!(ast.class_errors.len(), 1, "{:?}", ast.class_errors);
        assert!(ast.class_errors[0].starts_with("not yet supported: "));
    }
}
