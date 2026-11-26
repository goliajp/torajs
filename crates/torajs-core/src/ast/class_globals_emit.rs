//! The statements a class prologue is made of: the class index read
//! off the desugared program, the prototype and class objects, the
//! chain links and the registers.

use super::class_display_name;
use crate::ast::class_globals_register;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, Stmt};
use std::collections::{HashMap, HashSet};

/// Class-index derived from `desugar_classes`' output — shared by all
/// three emit helpers so the walk over `ast.stmts` only happens once.
pub(in crate::ast) struct ClassMetadata {
    pub(in crate::ast) class_names: Vec<String>,
    pub(in crate::ast) class_set: HashSet<String>,
    pub(in crate::ast) class_lengths: HashMap<String, usize>,
    pub(in crate::ast) static_shadow: HashSet<String>,
}

/// The prologue statements of every class `meta` lists: the
/// prototype and class objects, then the chain links and registers.
pub(super) fn prologue_stmts(ast: &mut Ast, meta: &ClassMetadata) -> Vec<Stmt> {
    let mut prepended: Vec<Stmt> = Vec::with_capacity(meta.class_names.len() * 3);
    emit_prototype_and_class_stmts(ast, meta, &mut prepended);
    emit_chain_and_registration_stmts(ast, meta, &mut prepended);
    prepended
}

/// Collect class names + lengths + static-shadow markers from the
/// post-`desugar_classes` FnDecl stream.
pub(super) fn collect_class_metadata(ast: &Ast) -> ClassMetadata {
    // Extract class names from the `__new_<C>` factories produced by
    // `desugar_classes`. (ClassDecl stmts are gone post-desugar; the
    // factory FnDecl names are the most stable handle.)
    let mut class_names: Vec<String> = Vec::new();
    // `C.length` per ES §15.7.13: the ctor's expected
    // argument count (formal params before the first default / rest).
    // The factory's params ARE the user ctor's, except a synthesized
    // derived default ctor (rest-shaped per spec, so length 0) —
    // desugar records those in `derived_default_ctor_classes`.
    let mut class_lengths: HashMap<String, usize> = HashMap::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl { name, params, .. } = s
            && let Some(c) = name.strip_prefix("__new_")
        {
            let len = if ast.injected_error_classes.contains(c) {
                // §20.5.1 / §20.5.6.2 — every Error-family ctor's
                // `length` is spec-pinned to 1, even though `message`
                // is optional (the injected ctor models that with a
                // `message = ""` default, which the expected-arg
                // count below would read as 0).
                1
            } else if ast.derived_default_ctor_classes.contains(c) {
                0
            } else {
                params
                    .iter()
                    .take_while(|p| p.default.is_none() && !p.is_rest)
                    .count()
            };
            class_names.push(c.to_string());
            class_lengths.insert(c.to_string(), len);
        }
    }
    let class_set: HashSet<String> = class_names.iter().cloned().collect();

    // A static method named
    // `name` / `length` shadows the synthesized reflection field
    // (§15.7.14: static members are own properties of the class):
    // the `__class_<C>` field holds the `__sm_<C>__<M>` fn value
    // instead of the string / number.
    let static_shadow: HashSet<String> = ast
        .stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::FnDecl { name, .. } if name.starts_with("__sm_") => {
                (name.ends_with("__name") || name.ends_with("__length")).then(|| name.clone())
            }
            _ => None,
        })
        .collect();

    ClassMetadata {
        class_names,
        class_set,
        class_lengths,
        static_shadow,
    }
}

/// P4.2 Phase B — `let __proto_<C>: any = {}` + `let __class_<C>: any
/// = { length, name, prototype: __proto_<C> }` for every class. The
/// `prototype` field is the value that `C.prototype` reads — same
/// any-box that `Object.getPrototypeOf(instance)` returns, so identity
/// holds across both paths via the P4.0 nested-Any-dynobj fix.
fn emit_prototype_and_class_stmts(ast: &mut Ast, meta: &ClassMetadata, out: &mut Vec<Stmt>) {
    // Singleton prototype object held in a top-level local; Phase A1's
    // class dynobj's `prototype` field points here, and
    // `Object.getPrototypeOf(instance)` lowers to a load on
    // `__proto_<class_name>`. Empty body — methods stay on the
    // nominal vtable for perf; this is the identity / introspection
    // substrate.
    for cname in &meta.class_names {
        let empty_obj = ast.add_expr(Expr::ObjectLit { fields: vec![] });
        out.push(Stmt::LetDecl {
            mutable: false,
            name: format!("__proto_{cname}"),
            type_ann: Some(kw::any()),
            init: empty_obj,
            is_var: false,
        });
    }

    for cname in &meta.class_names {
        // NamedEvaluation: an
        // anonymous class expression bound by a declaration or a
        // destructuring default reflects the binding identifier as
        // `.name` instead of the `__ClassExpr%<id>` synth name.
        let display = (crate::ast::injected_globals::url::reflected_name(ast, cname))
            .unwrap_or_else(|| class_display_name(ast, cname))
            .to_string();
        let name_expr = if meta.static_shadow.contains(&format!("__sm_{cname}__name")) {
            ast.add_expr(Expr::Ident(format!("__sm_{cname}__name")))
        } else {
            ast.add_expr(Expr::String(display.into()))
        };
        let proto_ident = ast.add_expr(Expr::Ident(format!("__proto_{cname}")));
        let length_expr = if meta
            .static_shadow
            .contains(&format!("__sm_{cname}__length"))
        {
            ast.add_expr(Expr::Ident(format!("__sm_{cname}__length")))
        } else {
            ast.add_expr(Expr::Number(meta.class_lengths[cname] as f64))
        };
        // §10.2.5 ClassDefinitionEvaluation runs SetFunctionLength →
        // SetFunctionName → MakeConstructor, so a class object's own
        // keys come out `length, name, prototype` — the order test262's
        // computed-property-names/class/static/method-*-order family
        // asserts. The dynobj keeps insertion order (`lower_dynobj_init`
        // walks `fields` in place, and `dynobj_keys_walk` never
        // reorders), so this vec IS the answer. The eval-unit twin
        // (`class_unit::make_unit`) has always written it this way; all
        // three values are a literal or a hoisted `__sm_<C>__` FnDecl
        // reference, so reading them in a different order is pure.
        let obj_expr = ast.add_expr(Expr::ObjectLit {
            fields: vec![
                ("length".into(), length_expr),
                ("name".into(), name_expr),
                ("prototype".into(), proto_ident),
            ],
        });
        out.push(Stmt::LetDecl {
            mutable: false,
            name: format!("__class_{cname}"),
            type_ann: Some(kw::any()),
            init: obj_expr,
            is_var: false,
        });
    }
}

/// Phase C prototype-chain wire + runtime side-table registration
/// (`__torajs_proto_register` / `__torajs_genfn_chain` /
/// `__torajs_class_register` / `__torajs_register_native_error`).
fn emit_chain_and_registration_stmts(ast: &mut Ast, meta: &ClassMetadata, out: &mut Vec<Stmt>) {
    let gen_class_set: HashSet<String> = ast.generator_factory_classes.values().cloned().collect();
    class_globals_register::emit_proto_chain_and_register(ast, meta, out);
    class_globals_register::emit_class_object_register(ast, meta, &gen_class_set, out);
    class_globals_register::emit_reify_stmts(ast, meta, &gen_class_set, out);
    class_globals_register::emit_native_error_register(ast, meta, out);
}
