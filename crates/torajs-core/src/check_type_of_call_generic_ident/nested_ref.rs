//! Generic class references nested inside a parameter and its argument.
//!
//! A generic method's receiver opens one layer (`Holder<T>` becomes its
//! field shape), but a field whose type is another generic class stays
//! nominal: the pattern holds `ClassRef("Box<T>")` where the argument
//! holds `ClassRef("Box<number>")`, and the unifier compares the two
//! keys as names. The pair is opened here, in lockstep, wherever both
//! sides name the same generic class with different type arguments, so
//! the unifier reads `T` off the instantiated field shape.

use std::collections::HashSet;

use crate::check::{Checker, StructFields, Type};
use crate::check_type_ann::expand_instantiation_full;

/// `(pattern, actual)` with every same-class generic reference pair
/// opened to its field shapes, or `None` when there is none to open.
pub(super) fn open_pair(
    checker: &Checker,
    type_params: &[String],
    pattern: &Type,
    actual: &Type,
) -> Option<(Type, Type)> {
    if !has_generic_ref(pattern) {
        return None;
    }
    let mut open_classes = HashSet::new();
    let opened = open(checker, type_params, pattern, actual, &mut open_classes);
    (opened.0 != *pattern || opened.1 != *actual).then_some(opened)
}

fn has_generic_ref(ty: &Type) -> bool {
    match ty {
        Type::ClassRef(n) => n.contains('<'),
        Type::Array(t) | Type::Nullable(t, _) => has_generic_ref(t),
        Type::Struct(fields) => fields.iter().any(|(_, t)| has_generic_ref(t)),
        Type::Function(args, ret) => args.iter().any(has_generic_ref) || has_generic_ref(ret),
        _ => false,
    }
}

fn head(key: &str) -> Option<&str> {
    key.find('<').map(|i| &key[..i])
}

fn open(
    checker: &Checker,
    type_params: &[String],
    pattern: &Type,
    actual: &Type,
    open_classes: &mut HashSet<String>,
) -> (Type, Type) {
    match (pattern, actual) {
        (Type::ClassRef(p), Type::ClassRef(a))
            if p != a && head(p).is_some_and(|h| head(a) == Some(h)) =>
        {
            let class = head(p).unwrap_or_default().to_string();
            // a class reached again inside its own shape is a recursive
            // instantiation, whose type arguments may grow each layer
            // (`next: L<T[]>`); the outer layer already read them, so
            // the inner pair binds nothing
            if open_classes.contains(&class) {
                return (actual.clone(), actual.clone());
            }
            let expand = |key: &str, tps: &[String]| {
                expand_instantiation_full(key, &checker.aliases, tps, &checker.generic_alias_decls)
            };
            let Some((po, ao)) = expand(p, type_params).zip(expand(a, &[])) else {
                return (pattern.clone(), actual.clone());
            };
            open_classes.insert(class.clone());
            let opened = open(checker, type_params, &po, &ao, open_classes);
            open_classes.remove(&class);
            opened
        }
        (Type::Array(p), Type::Array(a)) => {
            let (p, a) = open(checker, type_params, p, a, open_classes);
            (Type::Array(Box::new(p)), Type::Array(Box::new(a)))
        }
        (Type::Nullable(p, pn), Type::Nullable(a, an)) => {
            let (p, a) = open(checker, type_params, p, a, open_classes);
            (Type::nullable(p, *pn), Type::nullable(a, *an))
        }
        (Type::Struct(pf), Type::Struct(af)) if pf.len() == af.len() => {
            let mut ps = Vec::with_capacity(pf.len());
            let mut as_ = Vec::with_capacity(af.len());
            for ((pn, pt), (an, at)) in pf.iter().zip(af.iter()) {
                let (p, a) = open(checker, type_params, pt, at, open_classes);
                ps.push((pn.clone(), p));
                as_.push((an.clone(), a));
            }
            let rebuild = |fields, of: &StructFields| {
                Type::Struct(
                    StructFields::from(fields).with_optional(of.optional().iter().cloned()),
                )
            };
            (rebuild(ps, pf), rebuild(as_, af))
        }
        _ => (pattern.clone(), actual.clone()),
    }
}

#[cfg(test)]
mod tests {
    fn check_src(src: &str) -> Result<(), String> {
        let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
        let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
        crate::ast::desugar_classes(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        crate::check::check(&ast).map(|_| ())
    }

    // a field instantiating its own class with a growing argument never
    // repeats a key pair; the class name alone ends the opening
    #[test]
    fn growing_self_instantiation_ends() {
        check_src(
            "class L<T> { next: L<T[]> | null; v: T; \
             constructor(v: T) { this.v = v; this.next = null; } }\n\
             function head<T>(l: L<T>): T { return l.v; }\n\
             const n: number = head(new L<number>(3)) + 1;\n\
             const s: string = head(new L(\"a\")) + \"b\";\n",
        )
        .unwrap();
    }

    #[test]
    fn mutually_growing_instantiation_ends() {
        check_src(
            "class A<T> { b: B<T[]> | null = null; v: T; constructor(v: T) { this.v = v; } }\n\
             class B<T> { a: A<T> | null = null; w: T; constructor(w: T) { this.w = w; } }\n\
             function aval<T>(a: A<T>): T { return a.v; }\n\
             function bval<T>(b: B<T>): T { return b.w; }\n\
             const x: string = aval(new A<string>(\"x\"));\n\
             const y: boolean = bval(new B<boolean>(true));\n",
        )
        .unwrap();
    }

    // the same class side by side is no recursion: both pairs bind
    #[test]
    fn sibling_instantiations_both_bind() {
        check_src(
            "class Box<T> { v: T; constructor(v: T) { this.v = v; } }\n\
             class Pair<K, V> { k: Box<K>; v: Box<V>; \
             constructor(k: K, v: V) { this.k = new Box(k); this.v = new Box(v); } }\n\
             function first<K, V>(p: Pair<K, V>): K { return p.k.v; }\n\
             function second<K, V>(p: Pair<K, V>): V { return p.v.v; }\n\
             const p = new Pair(1, \"one\");\n\
             const k: number = first(p);\n\
             const v: string = second(p);\n",
        )
        .unwrap();
    }
}
