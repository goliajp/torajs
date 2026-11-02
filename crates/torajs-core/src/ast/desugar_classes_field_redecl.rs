//! A subclass field that redeclares an inherited one (§15.7.10).
//!
//! The field is defined on the instance again once `super()` returns:
//! [[DefineOwnProperty]] over the existing data property keeps its
//! place in the key order and replaces its value, with the subclass's
//! initializer or, without one, with `undefined`. The instance keeps
//! the parent's slot, so a receiver typed as the parent reads the same
//! storage, and the slot keeps the parent's type, which every value of
//! the redeclared type has to fit.

use super::desugar_classes_super::ClassIndexEntry;
use crate::ast::{Ast, Expr, PropKey, Stmt};
use std::collections::{HashMap, HashSet};

/// Whether a redeclaration as `own` of an inherited field typed
/// `parent` can keep the parent's slot. `own` fits it when it is the
/// same type, the parent's is `any`, or each member of `own` is a
/// member of the parent's union. Between primitive types that do not
/// fit, the program is TS2416's ("not assignable to the same property
/// in base type") and the slot stays the parent's: a value of the
/// redeclared type assigned to it is refused where it is written.
pub(super) fn keeps_parent_slot(parent: &str, own: &str) -> bool {
    let (parent, own) = (parent.trim(), own.trim());
    if parent == own || parent == "any" {
        return true;
    }
    // a subclass's own write into an inherited optional slot is stored
    // in another encoding than the parent's read expects (`x?: number`
    // written `4` reads back NaN through the parent), so a narrower
    // redeclaration is not admitted there yet
    if wrapped(parent, "__nullable(").is_some() {
        return false;
    }
    let (pm, om) = (members(parent), members(own));
    om.iter().all(|m| pm.contains(m)) || pm.iter().chain(&om).all(|m| PRIMITIVES.contains(m))
}

const PRIMITIVES: [&str; 6] = ["number", "string", "boolean", "bigint", "null", "undefined"];

/// The members of a union type annotation, split at its top level; the
/// annotation pass's own spellings (`__union(a|b)`, `__nullable(t)`)
/// are unions too.
fn members(t: &str) -> Vec<&str> {
    let t = t.trim();
    if let Some(u) = wrapped(t, "__union(") {
        return members(u).into_iter().flat_map(members).collect();
    }
    if let Some(n) = wrapped(t, "__nullable(") {
        let mut out = members(n);
        out.push("undefined");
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
    for (_, cname, _, parent, fields, _, ctor, ..) in class_index.iter_mut() {
        let (Some(parent), Some(ctor)) = (parent.as_deref(), ctor.as_mut()) else {
            continue;
        };
        let inherited = inherited_names(&own, parent);
        for (k, (f, _)) in fields.iter().enumerate() {
            let Some(name) = f.as_str().filter(|n| inherited.contains(*n)) else {
                continue;
            };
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
        ty_ann: "any".to_string(),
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
        assert!(keeps_parent_slot("number", "number"));
        assert!(keeps_parent_slot("any", "string"));
        assert!(keeps_parent_slot("number | string", "number"));
        assert!(keeps_parent_slot("number|string|null", "string | null"));
        assert!(keeps_parent_slot("__union(number|string)", "string"));
    }

    #[test]
    fn primitives_that_do_not_fit_are_the_programs_error() {
        assert!(keeps_parent_slot("number", "string"));
    }

    #[test]
    fn a_wider_or_unknown_type_does_not() {
        assert!(!keeps_parent_slot("number", "any"));
        assert!(!keeps_parent_slot("number", "number[]"));
        assert!(!keeps_parent_slot("Point", "Point3"));
        assert!(!keeps_parent_slot("__nullable(number)", "number"));
    }

    #[test]
    fn union_members_split_at_the_top_level() {
        assert_eq!(members("(a | b)[] | c"), vec!["(a | b)[]", "c"]);
        assert_eq!(members("(x: a) => b | c"), vec!["(x: a) => b | c"]);
        assert_eq!(members("__union(number|string)"), vec!["number", "string"]);
        assert_eq!(members("__nullable(number)"), vec!["number", "undefined"]);
        assert_eq!(members("__union(a)|b"), vec!["__union(a)", "b"]);
    }
}
