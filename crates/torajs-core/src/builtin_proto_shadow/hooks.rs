//! The two whole-program scans that answer "what did this module
//! install behind the typed tier's back" — the well-known symbol
//! handlers and the namespace statics.
//!
//! A sibling of [`super::scan`] rather than part of it: that file
//! answers which builtin PROTOTYPE members a module can reach, and
//! these two answer about two other objects entirely — the symbol
//! keys any value can carry, and the constructor's own members.
//! Splitting them apart is also what keeps `scan.rs` inside the
//! file-size limit.

use super::{ShadowSet, scan::str_literal};
use crate::ast::{Ast, Expr, ExprId};

/// The objects whose STATIC members the typed tier claims off the
/// callee's syntax: the constructors plus the three pure namespaces.
/// A write to one of their members is invisible to every such arm.
///
/// `Promise` is deliberately absent: its statics already have a
/// mechanism for this (rotation 448 — the combinators invoke a
/// patched `Promise.resolve` per element while the async driver's own
/// settle operations bypass it), and routing those call sites to the
/// any lane instead loses it — the two gate fixtures that cover it
/// went to a wrong answer and a SIGSEGV.
const STATIC_NAMESPACES: &[&str] = &[
    "Object", "Array", "String", "Number", "Boolean", "Date", "RegExp", "Map", "Set", "WeakMap",
    "WeakSet", "Function", "BigInt", "Symbol", "JSON", "Math", "Reflect",
];

/// Which `<Namespace>.<member>` pairs does this module write? Two
/// spellings name one: a member assignment (`Object.keys = f`) and a
/// `defineProperty` whose receiver is the namespace. A computed key
/// (`Math[k] = f`) names no member the scan can read, so the whole
/// namespace is recorded opaque.
///
/// A READ is not a write, and neither is a call: `Object.keys(o)` is
/// the very thing the answer protects.
pub(super) fn scan_namespace_statics(ast: &Ast, set: &mut ShadowSet) {
    // `as` layers are value pass-throughs — `(Object as any).keys = f`
    // writes the same property `Object.keys = f` does.
    let strip_as = |mut e: ExprId| {
        while let Expr::As { expr, .. } = ast.get_expr(e) {
            e = *expr;
        }
        e
    };
    let ns_of = |e: ExprId| match ast.get_expr(strip_as(e)) {
        Expr::Ident(n) => STATIC_NAMESPACES.iter().copied().find(|c| *c == n.as_str()),
        _ => None,
    };
    // A REMOVAL is a write too, and a louder one: `delete Object.keys`
    // makes `Object.keys(o)` a TypeError, and a route that folds the
    // call off the callee's syntax answers it anyway.
    let touch = |target: ExprId, set: &mut ShadowSet| match ast.get_expr(target) {
        Expr::Member { obj, name } => {
            if let Some(ns) = ns_of(*obj) {
                set.add_static_write(ns, name);
            }
        }
        Expr::Index { obj, index } => {
            if let Some(ns) = ns_of(*obj) {
                match str_literal(ast, *index) {
                    Some(k) => set.add_static_write(ns, &k),
                    None => set.add_static_opaque(ns),
                }
            }
        }
        _ => {}
    };
    for e in &ast.exprs {
        match e {
            Expr::Assign { target, .. } => touch(*target, set),
            Expr::Delete { expr } => touch(*expr, set),
            Expr::Call { callee, args } => {
                let Expr::Member { obj, name } = ast.get_expr(*callee) else {
                    continue;
                };
                if !matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Object" || n == "Reflect")
                {
                    continue;
                }
                if !matches!(name.as_str(), "defineProperty" | "defineProperties") {
                    continue;
                }
                let Some(ns) = args.first().copied().and_then(ns_of) else {
                    continue;
                };
                match args.get(1).copied().and_then(|k| str_literal(ast, k)) {
                    Some(k) if name == "defineProperty" => set.add_static_write(ns, &k),
                    _ => set.add_static_opaque(ns),
                }
            }
            _ => {}
        }
    }
}

/// Which global-object properties does this module write by name?
/// `globalThis.parseInt = f`, `globalThis["parseInt"] = f`, a delete
/// of either, and a bare `parseInt = f` — which is a global write
/// under the sloppy goal and a local one otherwise; recording both
/// costs a stand-down only for a name that is a builtin global.
///
/// `Object.defineProperty(globalThis, "k", d)` (or `Reflect.`) writes
/// `k`, and so do `Object.assign(globalThis, { k: v }, …)` and
/// `Object.defineProperties(globalThis, { k: d })`: each plain key of
/// an object literal in a source position, an accessor's key included
/// (assign reads it, defineProperties takes its value as the
/// descriptor).
///
/// Not recorded, registered rather than guessed:
/// - a COMPUTED `globalThis[k] = f`, and a computed key or a spread in
///   the literal of an assign / defineProperties. Standing every bare
///   global down on it would route reads to the global object for
///   names it may not carry, which is a worse answer than the fold;
/// - an assign / defineProperties whose source is not an object
///   literal (`Object.assign(globalThis, mocks)`): its keys are not in
///   the text;
/// - the global object reached through any name but `globalThis` and
///   `global` (`self`, `window`, a local alias of either).
pub(super) fn scan_global_writes(ast: &Ast, set: &mut ShadowSet) {
    each_global_write(ast, |name, _bare| set.add_global_write(name));
}

/// Does the module write the global-object property `name` through
/// the global object (an assignment, a delete or a defineProperty),
/// leaving bare writes of the name out?
pub(crate) fn writes_global_object_property(ast: &Ast, name: &str) -> bool {
    let mut hit = false;
    each_global_write(ast, |n, bare| hit |= !bare && n == name);
    hit
}

/// Each name [`each_global_write`] hands out, and the property or bare
/// name an increment or decrement writes.
pub(crate) fn written_globals(ast: &Ast, mut f: impl FnMut(&str, bool)) {
    each_global_write(ast, &mut f);
    for e in &ast.exprs {
        if let Expr::PostIncr { target, .. } = e {
            touch(ast, *target, &mut f);
        }
    }
}

/// Each global-object property name [`scan_global_writes`] records,
/// with whether the site is a bare-name write.
fn each_global_write(ast: &Ast, mut f: impl FnMut(&str, bool)) {
    let is_global_obj = |e: ExprId| is_global_obj(ast, e);
    for e in &ast.exprs {
        match e {
            Expr::Assign { target, .. } => touch(ast, *target, &mut f),
            Expr::Delete { expr } => touch(ast, *expr, &mut f),
            Expr::Call { callee, args } => {
                let Expr::Member { obj, name } = ast.get_expr(*callee) else {
                    continue;
                };
                let Expr::Ident(ns) = ast.get_expr(*obj) else {
                    continue;
                };
                if !args.first().copied().is_some_and(is_global_obj) {
                    continue;
                }
                match (ns.as_str(), name.as_str()) {
                    ("Object" | "Reflect", "defineProperty") => {
                        if let Some(k) = args.get(1).copied().and_then(|k| str_literal(ast, k)) {
                            f(&k, false);
                        }
                    }
                    ("Object", "assign") => {
                        for &src in &args[1..] {
                            literal_keys(ast, src, &mut f);
                        }
                    }
                    ("Object", "defineProperties") => {
                        if let Some(&props) = args.get(1) {
                            literal_keys(ast, props, &mut f);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// `e` is the global object by one of its two names. `as` layers are
/// value pass-throughs: `(globalThis as any).x` names the same property
/// `globalThis.x` does.
fn is_global_obj(ast: &Ast, mut e: ExprId) -> bool {
    while let Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    matches!(ast.get_expr(e), Expr::Ident(n) if n == "globalThis" || n == "global")
}

/// Hands `f` the global-object property the write target `target`
/// names, if it names one.
fn touch(ast: &Ast, target: ExprId, f: &mut impl FnMut(&str, bool)) {
    match ast.get_expr(target) {
        Expr::Ident(n) => f(n, true),
        Expr::Member { obj, name } if is_global_obj(ast, *obj) => f(name, false),
        Expr::Index { obj, index } if is_global_obj(ast, *obj) => {
            if let Some(k) = str_literal(ast, *index) {
                f(&k, false);
            }
        }
        _ => {}
    }
}

/// Each plain key of the object literal `e`, as a global-object
/// write. An accessor field is spelled `__getter_<k>` / `__setter_<k>`;
/// a computed key and a spread name nothing the text can read.
fn literal_keys(ast: &Ast, e: ExprId, f: &mut impl FnMut(&str, bool)) {
    let Expr::ObjectLit { fields } = ast.get_expr(e) else {
        return;
    };
    for (key, _) in fields {
        let key = key.as_wtf8().to_string_lossy();
        if key == "__spread__" || key.starts_with("__computed_") {
            continue;
        }
        let key = (key.strip_prefix("__getter_"))
            .or_else(|| key.strip_prefix("__setter_"))
            .unwrap_or(&key);
        f(key, false);
    }
}

pub(super) fn scan_symbol_hooks(ast: &Ast, set: &mut ShadowSet) {
    let symbol_prop = |e: ExprId| match ast.get_expr(e) {
        Expr::Member { obj, name } if matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Symbol") => {
            Some(name.as_str())
        }
        _ => None,
    };
    // A REMOVAL is a write: `delete Array.prototype[Symbol.iterator]`
    // makes `[...arr]` a TypeError, and the typed lanes that read the
    // backing store answer the elements instead.
    let touch = |target: ExprId, set: &mut ShadowSet| {
        if let Expr::Index { index, .. } = ast.get_expr(target)
            && let Some(p) = symbol_prop(*index)
        {
            set.add_symbol_hook(p);
        }
    };
    for e in &ast.exprs {
        match e {
            Expr::Assign { target, .. } => touch(*target, set),
            Expr::Delete { expr } => touch(*expr, set),
            Expr::Call { callee, args } => {
                let Expr::Member { obj, name } = ast.get_expr(*callee) else {
                    continue;
                };
                if !matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Object" || n == "Reflect")
                {
                    continue;
                }
                match name.as_str() {
                    "defineProperty" => {
                        if let Some(&k) = args.get(1)
                            && let Some(p) = symbol_prop(k)
                        {
                            set.add_symbol_hook(p);
                        }
                    }
                    "defineProperties"
                        if args.get(1).is_some_and(|&d| {
                            matches!(ast.get_expr(d), Expr::ObjectLit { fields }
                                if fields.iter().any(|(n, _)| n.starts_with("__computed_")))
                        }) =>
                    {
                        set.set_symbol_hook_opaque();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// Might this module have changed what turning an ARRAY into a string
/// does?
///
/// The method-call gate (`ShadowSet::shadows`) serves calls, which the
/// checker stands down by typing the callee `any`. A COERCION has no
/// callee to type:
/// `String(xs)`, `xs + ""`, a template substitution and `Number(xs)`
/// fold straight to the join kernel, so they kept answering "1,2"
/// while `xs.toString()` right next to them answered the patch.
///
/// Two names, because §7.1.17 resolves `toString` on the receiver and
/// §23.1.3.36 then resolves `join` — the direct kernel is that whole
/// program only while neither has been touched. `Object` counts for
/// both through `reaches`, since the walk ends there.
pub(crate) fn arr_to_string_shadowed(set: &ShadowSet) -> bool {
    !set.is_empty() && (set.shadows("Array", "toString") || set.shadows("Array", "join"))
}
