//! A subclass field that redeclares an inherited one (§15.7.10).
//!
//! The field is defined on the instance again once `super()` returns:
//! [[DefineOwnProperty]] over the existing data property keeps its
//! place in the key order and replaces its value, with the subclass's
//! initializer or, without one, with `undefined`. The instance keeps
//! the parent's slot, so a receiver typed as the parent reads the same
//! storage, and the slot keeps the parent's type, which every value of
//! the redeclared type has to fit.

mod declare;

pub(super) use declare::declared_views;

use super::desugar_classes_super::ClassIndexEntry;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, PropKey, Stmt};
use std::collections::{HashMap, HashSet};

/// What a redeclaration of an inherited field does to its slot.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Redecl {
    /// Every value of the redeclared type fits the parent's slot, which
    /// the instance keeps.
    KeepsSlot,
    /// The redeclared type is not assignable to the parent's (TS2416).
    NotAssignable,
    /// Assignable, but the slot cannot hold it yet.
    Unsupported,
}

/// How a redeclaration as `own` of an inherited field typed `parent`
/// treats the parent's slot. `own` fits it when it is the same type,
/// the parent's is `any`, or each member of `own` is a member of the
/// parent's union. An optional parent slot (`x?: number`) is no
/// exception: the subclass takes the parent's plain optional mark for
/// it, so both views store and read it in one encoding.
///
/// Between primitive types, a member of `own` outside the parent's
/// union (`x: string` over `x: number`, `x: number | string` over
/// `x: number`) makes the property not assignable to the same property
/// in the base type: TS2416, a type error with no run-time meaning, so
/// the program is refused at compile time whether or not the
/// redeclaration has an initializer. Without one, nothing else would
/// catch it: the field is defined as `undefined`, which never reaches
/// a write the checker sees.
pub(super) fn redeclared(parent: &str, own: &str) -> Redecl {
    let (parent, own) = (parent.trim(), own.trim());
    if parent == own || kw::is_any(parent) {
        return Redecl::KeepsSlot;
    }
    let (pm, om) = (members(parent), members(own));
    if !om.iter().all(|m| pm.contains(m)) {
        return match pm.iter().chain(&om).all(|m| PRIMITIVES.contains(m)) {
            true => Redecl::NotAssignable,
            false => Redecl::Unsupported,
        };
    }
    Redecl::KeepsSlot
}

pub(super) const PRIMITIVES: [&str; 6] = [
    kw::NUMBER,
    kw::STRING,
    kw::BOOLEAN,
    kw::BIGINT,
    kw::NULL,
    kw::UNDEFINED,
];

/// The members of a union type annotation, split at its top level; the
/// annotation pass's own spellings (`__union(a|b)`, `__null(t)`,
/// `__undef(t)`, `__nullish(t)`) are unions too.
pub(super) fn members(t: &str) -> Vec<&str> {
    let t = t.trim();
    if let Some(u) = wrapped(t, "__union(") {
        return members(u).into_iter().flat_map(members).collect();
    }
    if let Some((m, _)) = crate::ast::type_ann::nullish::nullish_marker(t)
        && let Some(n) = wrapped(t, m.marker())
    {
        let mut out = members(n);
        out.push(kw::UNDEFINED);
        return out;
    }
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    let mut prev = ' ';
    for (i, c) in t.char_indices() {
        let arrow = prev == '=';
        prev = c;
        match c {
            '(' | '<' | '[' | '{' => depth += 1,
            // a function type's return type runs to the end
            '>' if arrow && depth == 0 => return vec![t.trim()],
            '>' if arrow => {}
            ')' | '>' | ']' | '}' => depth -= 1,
            '|' if depth == 0 => {
                out.push(t[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(t[start..].trim());
    out
}

/// The argument list of `t` when all of `t` is one `<w>…)` wrapper.
fn wrapped<'a>(t: &'a str, w: &str) -> Option<&'a str> {
    let rest = t.strip_prefix(w)?;
    let mut depth = 1;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return (i + 1 == rest.len()).then(|| &rest[..i]);
        }
    }
    None
}

/// Define each redeclared inherited field the subclass gives no
/// initializer as `undefined`, among the field initializers in
/// declaration order.
pub(super) fn define_bare_redeclared(ast: &mut Ast, class_index: &mut [ClassIndexEntry]) {
    let own: HashMap<String, (Option<String>, HashSet<String>)> = (class_index.iter())
        .map(|(_, c, _, parent, fields, ..)| {
            let names = fields.iter().map(|(f, _)| f.lossy().into_owned()).collect();
            (c.clone(), (parent.clone(), names))
        })
        .collect();
    declare::refuse_unparented_declares(ast, class_index, &own);
    for (_, cname, _, parent, fields, _, ctor, .., decl_id) in class_index.iter_mut() {
        let (Some(parent), Some(ctor)) = (parent.as_deref(), ctor.as_mut()) else {
            continue;
        };
        let inherited = inherited_names(&own, parent);
        for (k, (f, _)) in fields.iter().enumerate() {
            let Some(name) = f.as_str().filter(|n| inherited.contains(*n)) else {
                continue;
            };
            // a `declare` field defines nothing: the parent's value stays
            if ast.field_modifiers.is_declared(*decl_id, f) {
                continue;
            }
            let run = super::hoist_gen_fn_exprs_self_write::ctor_field_inits(ast, &ctor.body);
            if run
                .clone()
                .any(|i| init_target(ast, &ctor.body[i]) == Some(name))
            {
                continue;
            }
            let at = insert_at(ast, &ctor.body, run, fields, k);
            let stmt = define_undefined(ast, name);
            ctor.body.insert(at, stmt);
            if let Some(end) = ast.ctor_field_init_end.get_mut(cname.as_str())
                && at <= *end
            {
                *end += 1;
            }
        }
    }
}

/// Every field name a class's ancestors declare.
fn inherited_names(
    own: &HashMap<String, (Option<String>, HashSet<String>)>,
    parent: &str,
) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut at = Some(parent);
    let mut seen = HashSet::new();
    while let Some(c) = at.filter(|c| seen.insert(*c)) {
        let Some((p, names)) = own.get(c) else { break };
        out.extend(names.iter().cloned());
        at = p.as_deref();
    }
    out
}

/// The field a spliced initializer statement defines.
fn init_target<'a>(ast: &'a Ast, s: &Stmt) -> Option<&'a str> {
    let Stmt::Expr(e) = s else { return None };
    let Expr::Assign { target, .. } = ast.get_expr(*e) else {
        return None;
    };
    match ast.get_expr(*target) {
        Expr::Member { name, .. } => Some(name),
        _ => None,
    }
}

/// Where the field declared `k`-th goes among the initializers: in
/// front of the first one for a field declared after it, along with
/// the class expressions declared for that initializer.
fn insert_at(
    ast: &Ast,
    body: &[Stmt],
    run: std::ops::Range<usize>,
    fields: &[(PropKey, String)],
    k: usize,
) -> usize {
    let later: HashSet<&str> = fields[k + 1..]
        .iter()
        .filter_map(|(f, _)| f.as_str())
        .collect();
    let mut lead = run.start;
    for i in run.clone() {
        if matches!(body[i], Stmt::ClassDecl { .. }) {
            continue;
        }
        if init_target(ast, &body[i]).is_some_and(|n| later.contains(n)) {
            return lead;
        }
        lead = i + 1;
    }
    run.end
}

/// `(this as any).<name> = undefined`, recorded as a field initializer.
fn define_undefined(ast: &mut Ast, name: &str) -> Stmt {
    let this = ast.add_expr(Expr::This);
    let obj = ast.add_expr(Expr::As {
        expr: this,
        ty_ann: kw::any(),
    });
    let target = ast.add_expr(Expr::Member {
        obj,
        name: name.to_string(),
    });
    let value = ast.add_expr(Expr::Ident("undefined".into()));
    let at = (ast.class_field_init_roots).partition_point(|r| r.0 < value.0);
    ast.class_field_init_roots.insert(at, value);
    Stmt::Expr(ast.add_expr(Expr::Assign { target, value }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrower_type_keeps_the_parent_slot() {
        let keeps = |p, o| redeclared(p, o) == Redecl::KeepsSlot;
        assert!(keeps("number", "number"));
        assert!(keeps("any", "string"));
        assert!(keeps("number | string", "number"));
        assert!(keeps("number|string|null", "string | null"));
        assert!(keeps("__union(number|string)", "string"));
        assert!(keeps("__undef(number)", "number"));
        assert!(keeps("__null(number|null)", "number"));
    }

    #[test]
    fn a_primitive_outside_the_parents_union_is_ts2416() {
        let refused = |p, o| redeclared(p, o) == Redecl::NotAssignable;
        assert!(refused("number", "string"));
        assert!(refused("number", "number | string"));
        assert!(refused("number", "__nullish(number)"));
        assert!(refused("__undef(number)", "string"));
        assert!(refused("string | null", "boolean"));
    }

    #[test]
    fn an_unknown_type_is_not_supported_yet() {
        let unsupported = |p, o| redeclared(p, o) == Redecl::Unsupported;
        assert!(unsupported("number", "any"));
        assert!(unsupported("number", "number[]"));
        assert!(unsupported("Point", "Point3"));
    }

    /// The class desugar's refusals of `src`.
    fn desugar(src: &str) -> Vec<String> {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        crate::ast::desugar_classes(&mut ast);
        ast.class_errors
    }

    fn refused_with(src: &str, start: &str, has: &str) {
        let errors = desugar(src);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].starts_with(start) && errors[0].contains(has),
            "{errors:?}"
        );
    }

    #[test]
    fn a_bare_redeclaration_of_another_primitive_is_refused() {
        let src = "class P { x: number = 1; }\nclass Q extends P { x: string; }\nnew Q();\n";
        refused_with(src, "type error: ", "TS2416");
    }

    #[test]
    fn a_wider_redeclaration_is_refused() {
        let src =
            "class P { x: number = 1; }\nclass Q extends P { x: number | string; }\nnew Q();\n";
        refused_with(src, "type error: ", "TS2416");
    }

    #[test]
    fn an_unknown_or_primitive_widening_of_a_class_union_is_ts2416() {
        let unknown = "class P { x: number = 1; }\nclass Q extends P { x: unknown = 1; }\n";
        refused_with(unknown, "type error: ", "TS2416");
        let wider = "class C { }\nclass P { x: C | null = null; }\n\
                     class Q extends P { x: C | null | string = \"s\"; }\n";
        refused_with(wider, "type error: ", "TS2416");
    }

    #[test]
    fn a_redeclaration_as_any_is_not_supported_yet() {
        let src = "class P { x: number = 1; }\nclass Q extends P { x: any = \"s\"; }\n";
        refused_with(src, "not yet supported: ", "`x: number` as `any`");
    }

    #[test]
    fn a_field_declared_twice_is_ts2300() {
        refused_with("class P { x = 1; x = 2; }\n", "type error: ", "TS2300");
    }

    #[test]
    fn union_members_split_at_the_top_level() {
        assert_eq!(members("(a | b)[] | c"), vec!["(a | b)[]", "c"]);
        assert_eq!(members("(x: a) => b | c"), vec!["(x: a) => b | c"]);
        assert_eq!(members("__union(number|string)"), vec!["number", "string"]);
        assert_eq!(members("__undef(number)"), vec!["number", "undefined"]);
        assert_eq!(members("__union(a)|b"), vec!["__union(a)", "b"]);
    }
}
