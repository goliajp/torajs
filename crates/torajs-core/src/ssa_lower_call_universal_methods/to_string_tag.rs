//! Which class instances can answer a `Symbol.toStringTag` to
//! Object.prototype.toString (§20.1.3.6 step 15), decided once per
//! program.
//!
//! The symbol is reachable only through the `Symbol` constructor's
//! property (or a key list that copies it out of some object), so a
//! program decides which classes carry a tag where it spells
//! `toStringTag`. Every spelling is classified:
//!
//! - a class's computed member key `[Symbol.toStringTag]` tags that
//!   class;
//! - the key of `Object.defineProperty(C.prototype, Symbol.toStringTag,
//!   …)` (or `Reflect.defineProperty`) tags the class `C`;
//! - the key of a property read `x[Symbol.toStringTag]` tags nothing.
//!
//! Any other spelling (an alias, an object literal key, an assignment
//! target, an argument elsewhere), any use of `Symbol` other than a
//! literal member read, a call or `typeof` (`Symbol[k]`,
//! `Reflect.ownKeys(Symbol)`, `const S = Symbol`), and any call of a
//! member named `getOwnPropertySymbols` / `ownKeys` leaves the tag
//! untraceable: then every class instance may carry one.
//!
//! A receiver typed as class `R` may carry a tag when a tagged class is
//! `R`, an ancestor of `R` (inherited), or a descendant of `R` (the
//! value may be an instance of the subclass).

use std::collections::HashSet;

use crate::ast::desugar_with::walk::expr_node_children;
use crate::ast::{Ast, Expr, ExprId};

const TAG: &str = "toStringTag";

pub(crate) enum TagClasses {
    /// The tag cannot be traced: any class instance may carry one.
    Any,
    /// The classes a tag may be read from on an instance typed as one
    /// of them: each tagged class and its ancestors.
    Reach {
        tagged: HashSet<String>,
        with_ancestors: HashSet<String>,
    },
}

impl TagClasses {
    pub(crate) fn of(ast: &Ast) -> Self {
        let mut parent: Vec<Option<ExprId>> = vec![None; ast.exprs.len()];
        for (i, e) in ast.exprs.iter().enumerate() {
            for c in expr_node_children(e) {
                parent[c.0 as usize] = Some(ExprId(i as u32));
            }
        }
        let class_keys: Vec<(&str, ExprId)> = (ast.class_computed_keys.iter())
            .map(|((c, _), k)| (c.as_str(), *k))
            .collect();
        let mut tagged: HashSet<String> = HashSet::new();
        for (i, e) in ast.exprs.iter().enumerate() {
            let eid = ExprId(i as u32);
            let up = parent[i];
            match e {
                Expr::Ident(n) if n == "Symbol" => {
                    if !plain_symbol_use(ast, eid, up) {
                        return TagClasses::Any;
                    }
                }
                Expr::Member { name, .. } if is_key_list(name) => {
                    if up.is_some_and(
                        |p| matches!(ast.get_expr(p), Expr::Call { callee, .. } if *callee == eid),
                    ) {
                        return TagClasses::Any;
                    }
                }
                _ => {}
            }
            if !spells_tag(e) {
                continue;
            }
            if let Some((c, _)) = class_keys.iter().find(|(_, k)| *k == eid) {
                tagged.insert(c.to_string());
                continue;
            }
            match up.map(|p| (p, ast.get_expr(p))) {
                Some((p, Expr::Index { index, .. })) if *index == eid && !written(ast, p) => {}
                Some((_, Expr::Call { callee, args })) => {
                    match define_target(ast, *callee, args, eid) {
                        Some(c) => {
                            tagged.insert(c);
                        }
                        None => return TagClasses::Any,
                    }
                }
                _ => return TagClasses::Any,
            }
        }
        let mut with_ancestors = HashSet::new();
        for t in &tagged {
            let mut cur = Some(t.clone());
            while let Some(c) = cur {
                cur = ast.class_parents.get(&c).cloned().flatten();
                with_ancestors.insert(c);
            }
        }
        TagClasses::Reach {
            tagged,
            with_ancestors,
        }
    }

    /// Whether an instance typed as class `class` may answer a tag.
    pub(crate) fn may_tag(&self, ast: &Ast, class: &str) -> bool {
        let TagClasses::Reach {
            tagged,
            with_ancestors,
        } = self
        else {
            return true;
        };
        if with_ancestors.contains(class) {
            return true;
        }
        // a builtin ancestor (`Map`, `Promise`, `Uint8Array` …) gives its
        // own `@@toStringTag`; desugaring strips that heritage from
        // `class_parents` into `builtin_class_parents`
        let mut cur = Some(class.to_string());
        while let Some(c) = cur {
            if tagged.contains(&c)
                || ast.builtin_class_parents.contains_key(&c)
                || !ast.class_parents.contains_key(&c)
            {
                return true;
            }
            cur = ast.class_parents.get(&c).cloned().flatten();
        }
        false
    }
}

fn spells_tag(e: &Expr) -> bool {
    match e {
        Expr::Member { name, .. } => name == TAG,
        Expr::String(s) => s == TAG,
        _ => false,
    }
}

fn is_key_list(name: &str) -> bool {
    matches!(name, "getOwnPropertySymbols" | "ownKeys")
}

/// `Symbol.x`, `Symbol["x"]`, `Symbol(…)`, `Symbol.for(…)` or
/// `typeof Symbol`: a use that hands out no property chosen at run
/// time.
fn plain_symbol_use(ast: &Ast, eid: ExprId, up: Option<ExprId>) -> bool {
    let Some(p) = up else {
        return false;
    };
    match ast.get_expr(p) {
        Expr::Member { obj, .. } => *obj == eid,
        Expr::Index { obj, index } => {
            *obj == eid && matches!(ast.get_expr(*index), Expr::String(_))
        }
        Expr::Call { callee, .. } => *callee == eid,
        Expr::TypeOf { .. } => true,
        _ => false,
    }
}

/// The target of an assignment, an update or a `delete`.
fn written(ast: &Ast, eid: ExprId) -> bool {
    ast.exprs.iter().any(|e| match e {
        Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => *target == eid,
        Expr::Delete { expr } => *expr == eid,
        _ => false,
    })
}

/// The class `C` of `Object.defineProperty(C.prototype, <key>, …)` /
/// `Reflect.defineProperty(…)` when `key` is that call's second
/// argument.
fn define_target(ast: &Ast, callee: ExprId, args: &[ExprId], key: ExprId) -> Option<String> {
    let Expr::Member { obj, name } = ast.get_expr(callee) else {
        return None;
    };
    if name != "defineProperty"
        || !matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Object" || n == "Reflect")
        || args.get(1) != Some(&key)
    {
        return None;
    }
    let class = match ast.get_expr(*args.first()?) {
        Expr::Member { obj, name } if name == "prototype" => match ast.get_expr(*obj) {
            Expr::Ident(n) => n.strip_prefix("__class_").unwrap_or(n),
            _ => return None,
        },
        Expr::Ident(n) => n.strip_prefix("__proto_")?,
        _ => return None,
    };
    ast.class_parents
        .contains_key(class)
        .then(|| class.to_string())
}

#[cfg(test)]
mod tests {
    use super::TagClasses;
    use crate::{lexer, parser};

    /// `None` when the tag cannot be traced, else whether each class
    /// may answer one.
    fn may(src: &str, classes: &[&str]) -> Option<Vec<bool>> {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast = parser::parse(src, &tokens).expect("parses");
        crate::ast::desugar_classes(&mut ast);
        match TagClasses::of(&ast) {
            TagClasses::Any => None,
            tags => Some(classes.iter().map(|c| tags.may_tag(&ast, c)).collect()),
        }
    }

    #[test]
    fn a_class_key_tags_that_class_alone() {
        let src = "class K { get [Symbol.toStringTag](): string { return \"K\"; } }\nclass P { n = 1; }\n";
        assert_eq!(may(src, &["K", "P"]), Some(vec![true, false]));
        let read = "const r = (x: any): any => x[Symbol.toStringTag];\nclass P { n = 1; }\n";
        assert_eq!(may(read, &["P"]), Some(vec![false]));
        assert_eq!(may("class P { n = 1; }\n", &["P"]), Some(vec![false]));
        let builtin = "class M extends Map<string, number> {}\nclass N extends M {}\n";
        assert_eq!(may(builtin, &["M", "N"]), Some(vec![true, true]));
    }

    #[test]
    fn a_key_the_compiler_cannot_follow_reaches_every_class() {
        assert_eq!(may("const t = Symbol.toStringTag;\n", &[]), None);
        assert_eq!(
            may("const k = \"a\";\nconst s = (Symbol as any)[k];\n", &[]),
            None
        );
        assert_eq!(may("console.log(Reflect.ownKeys(Symbol));\n", &[]), None);
        assert_eq!(
            may("const o = { [Symbol.toStringTag]: \"T\" };\n", &[]),
            None
        );
    }
}
