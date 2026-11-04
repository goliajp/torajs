//! The members each class declares itself, read off the method bodies
//! the class desugar emits (`__cm_<C>__<m>`) and the accessor records.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::sigs::Face;
use super::{TABLE, Table, chain};

/// Built once per AST, on its first check: every check of a program
/// reads the same declarations.
pub(crate) fn install(ast: &crate::ast::Ast) {
    let table = ast.class_method_table.get_or_init(|| Rc::new(build(ast)));
    TABLE.with(|t| *t.borrow_mut() = table.clone());
}

fn build(ast: &crate::ast::Ast) -> Table {
    let accessors: HashSet<&String> = (ast.accessor_getters.values())
        .chain(ast.accessor_setters.values())
        .collect();
    let class_key = |(c, k): &(String, crate::ast::PropKey)| {
        let k = crate::ast::mangle_key(k).into_owned();
        ast.class_parents.contains_key(c).then(|| (c.clone(), k))
    };
    let getters = (ast.accessor_getters.iter()).map(|(key, f)| (key, f, Face::Get));
    let setters = (ast.accessor_setters.iter()).map(|(key, f)| (key, f, Face::Set));
    let accessor_faces: HashMap<&String, (String, String, Face)> = (getters.chain(setters))
        .filter_map(|(key, f, face)| class_key(key).map(|(c, k)| (f, (c, k, face))))
        .collect();
    let mut methods: HashMap<String, HashSet<String>> = HashMap::new();
    let mut members: HashMap<String, HashSet<String>> = HashMap::new();
    let mut sigs: super::sigs::Sigs = HashMap::new();
    let enter = |to: &mut HashMap<String, HashSet<String>>, c: &str, m: &str| {
        to.entry(c.to_string()).or_default().insert(m.to_string());
    };
    for s in &ast.stmts {
        let crate::ast::Stmt::FnDecl {
            name,
            params,
            return_type,
            ..
        } = s
        else {
            continue;
        };
        let Some(rest) = name.strip_prefix("__cm_") else {
            continue;
        };
        if accessors.contains(name) {
            if let Some((c, k, face)) = accessor_faces.get(name) {
                let sig = super::sigs::of(params, return_type);
                (sigs.entry(c.clone()).or_default()).insert((k.clone(), *face), sig);
            }
            continue;
        }
        let split = (params.first())
            .and_then(|p| declared_split(ast, p, rest))
            .or_else(|| split_class_method(ast, rest));
        match split {
            Some((c, m, true)) => {
                let sig = super::sigs::of(params, return_type);
                sigs.entry(c.to_string())
                    .or_default()
                    .insert((m.to_string(), Face::Call), sig);
                enter(&mut methods, c, m);
                enter(&mut members, c, m);
            }
            Some((c, m, false)) => enter(&mut members, c, m),
            None => {}
        }
    }
    let faces = (ast.accessor_getters.keys()).chain(ast.accessor_setters.keys());
    for (c, k) in faces.filter_map(class_key) {
        enter(&mut members, &c, &k);
    }
    let mut hidden: HashMap<String, HashSet<String>> = HashMap::new();
    for (key, vis) in &ast.member_visibility {
        if *vis != crate::ast::Visibility::Public
            && let Some((c, k)) = class_key(key)
        {
            enter(&mut hidden, &c, &k);
        }
    }
    let builtin_below = (ast.class_parents.keys())
        .filter(|c| chain(&ast.class_parents, c).any(|a| ast.builtin_class_parents.contains_key(a)))
        .cloned()
        .collect();
    Table {
        members,
        methods,
        hidden,
        parents: ast.class_parents.clone(),
        builtin_below,
        sigs,
    }
}

/// `<class>__<method>` split at the class the method's `__this` names,
/// for a method the program wrote: a name with `__` inside it
/// (`a__b`) splits there no other way, `N__a`'s `b` being spelled
/// alike. A twin or an internal body is left to [`split_class_method`].
fn declared_split<'a>(
    ast: &crate::ast::Ast,
    this: &crate::ast::Param,
    rest: &'a str,
) -> Option<(&'a str, &'a str, bool)> {
    let ann = this.type_ann.as_deref().filter(|_| this.name == "__this")?;
    let c = ann.split('<').next().unwrap_or(ann);
    let m = rest.strip_prefix(c)?.strip_prefix("__")?;
    let c = &rest[..c.len()];
    let plain = ast.class_parents.contains_key(c)
        && !m.contains("$$")
        && m != "ctor"
        && crate::ssa_lower_call_vtable_dispatch::by_name::dispatchable(m);
    plain.then_some((c, m, true))
}

/// `<class>__<method>` split at the class the program declares, and
/// whether a call can name the method as written. The method under
/// `[Symbol.iterator]` is a member a structural check asks for, but
/// no call names it; other internal `__` names and twins are neither.
fn split_class_method<'a>(
    ast: &crate::ast::Ast,
    rest: &'a str,
) -> Option<(&'a str, &'a str, bool)> {
    let mut from = 0;
    while let Some(at) = rest[from..].find("__") {
        let (c, m) = (&rest[..from + at], &rest[from + at + 2..]);
        if ast.class_parents.contains_key(c) {
            if m.contains("$$") {
                return None;
            }
            if m == "__sym_Symbol_iterator__" {
                return Some((c, m, false));
            }
            let plain =
                m != "ctor" && crate::ssa_lower_call_vtable_dispatch::by_name::dispatchable(m);
            return (plain && !m.contains("__")).then_some((c, m, true));
        }
        from += at + 2;
    }
    None
}
