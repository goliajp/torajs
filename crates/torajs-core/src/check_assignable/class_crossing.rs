//! An instance of one class admitted where another class's instance is
//! expected (`const n: N = new P()`, with neither extending the other).
//!
//! Class types are structural: `P` fits `N` when it has every member
//! `N` declares. The field half is the struct rule; the method half is
//! checked here, since a class keeps its methods out of the instance
//! layout the struct rule compares — a `P` without `N`'s `m` is refused
//! the way a missing field is.
//! Every admitted crossing is noted, so that a call of `m` through an
//! `N`-typed receiver can tell the classes whose instances may stand
//! behind it, each of which runs its own `m`. The notes gather over one
//! check round, like the interface witness flows beside them, and the
//! round that lowers settles them into `Ast::class_crossings`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::check::Type;

mod demote;
pub(crate) use demote::{alt_method, held, misses_body, stale};

/// The method names each class declares itself, and the class tree.
#[derive(Debug, Default)]
pub struct Table {
    methods: HashMap<String, HashSet<String>>,
    parents: HashMap<String, Option<String>>,
    /// classes below a builtin (`extends Error`), whose inherited
    /// members this table does not list
    builtin_below: HashSet<String>,
}

#[derive(Debug, Default)]
struct Notes {
    /// target class → the classes whose instances were admitted there
    crossings: BTreeMap<String, BTreeSet<String>>,
    /// (target, source, method): a refusal for a missing method
    missing: BTreeSet<(String, String, String)>,
}

thread_local! {
    static TABLE: RefCell<Rc<Table>> = RefCell::new(Rc::default());
    static NOTES: RefCell<Notes> = RefCell::new(Notes::default());
}

/// The members every object inherits from `Object.prototype`.
const OBJECT_PROTO: [&str; 7] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
];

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
    let mut methods: HashMap<String, HashSet<String>> = HashMap::new();
    for s in &ast.stmts {
        let crate::ast::Stmt::FnDecl { name, .. } = s else {
            continue;
        };
        let Some(rest) = name.strip_prefix("__cm_") else {
            continue;
        };
        if accessors.contains(name) {
            continue;
        }
        if let Some((c, m)) = split_class_method(ast, rest) {
            methods
                .entry(c.to_string())
                .or_default()
                .insert(m.to_string());
        }
    }
    let builtin_below = (ast.class_parents.keys())
        .filter(|c| chain(&ast.class_parents, c).any(|a| ast.builtin_class_parents.contains_key(a)))
        .cloned()
        .collect();
    Table {
        methods,
        parents: ast.class_parents.clone(),
        builtin_below,
    }
}

/// `<class>__<method>` split at the class the program declares; a name
/// the any lane cannot look up as written (internal `__` names, mangled
/// computed keys) is no member a structural check can ask for.
fn split_class_method<'a>(ast: &crate::ast::Ast, rest: &'a str) -> Option<(&'a str, &'a str)> {
    let mut from = 0;
    while let Some(at) = rest[from..].find("__") {
        let (c, m) = (&rest[..from + at], &rest[from + at + 2..]);
        if ast.class_parents.contains_key(c) {
            let plain =
                m != "ctor" && crate::ssa_lower_call_vtable_dispatch::by_name::dispatchable(m);
            return (plain && !m.contains("__") && !m.contains("$$")).then_some((c, m));
        }
        from += at + 2;
    }
    None
}

fn chain<'a>(
    parents: &'a HashMap<String, Option<String>>,
    c: &'a str,
) -> impl Iterator<Item = &'a str> + 'a {
    std::iter::successors(Some(c), move |c| parents.get(*c)?.as_deref()).take(parents.len() + 1)
}

pub(crate) fn begin_round() {
    NOTES.with(|n| *n.borrow_mut() = Notes::default());
}

/// The class a placeholder names, without its type arguments.
fn class_of(t: &Type) -> Option<&str> {
    let Type::ClassRef(c) = t else { return None };
    let c = c.split('<').next().unwrap_or(c);
    Some(c.split("$$").next().unwrap_or(c))
}

/// The two classes of a pairing that crosses between unrelated (or
/// upward-related) classes: `from` is not `to` nor below it.
fn crossing<'a>(table: &Table, to: &'a Type, from: &'a Type) -> Option<(&'a str, &'a str)> {
    let (to, from) = (class_of(to)?, class_of(from)?);
    if !table.parents.contains_key(to) || !table.parents.contains_key(from) {
        return None;
    }
    (!chain(&table.parents, from).any(|a| a == to)).then_some((to, from))
}

/// `Some(false)` when `from`, an instance of another class, lacks a
/// method `to` declares (noted for the diagnostic); `None` leaves the
/// pairing to the structural rules. Arrays and nullables are peeled
/// pairwise first. A field of the method's name (`m = () => …`) in
/// `from`'s layout (`class_structs`) is the member.
pub(crate) fn methods_fit(
    to: &Type,
    from: &Type,
    class_structs: &HashMap<String, Type>,
) -> Option<bool> {
    match (to, from) {
        (Type::Array(t), Type::Array(f)) | (Type::Nullable(t), Type::Nullable(f)) => {
            return methods_fit(t, f, class_structs);
        }
        (Type::Nullable(t), f) => return methods_fit(t, f, class_structs),
        _ => {}
    }
    if class_of(to)? == class_of(from)? {
        return None;
    }
    let table = TABLE.with(|t| t.borrow().clone());
    let (to, from) = crossing(&table, to, from)?;
    if table.builtin_below.contains(from) {
        return None;
    }
    let field = |m: &str| match class_structs.get(from) {
        Some(Type::Struct(fs)) => fs.iter().any(|(k, _)| k == m),
        _ => false,
    };
    let has = |m: &str| {
        OBJECT_PROTO.contains(&m)
            || chain(&table.parents, from)
                .any(|c| table.methods.get(c).is_some_and(|ms| ms.contains(m)))
            || field(m)
    };
    let mut wanted: Vec<&String> = chain(&table.parents, to)
        .filter_map(|c| table.methods.get(c))
        .flatten()
        .collect();
    wanted.sort();
    let missing = wanted.into_iter().find(|m| !has(m))?;
    NOTES.with(|n| {
        let note = (to.to_string(), from.to_string(), missing.clone());
        n.borrow_mut().missing.insert(note);
    });
    Some(false)
}

/// Note an admitted pairing that lets an instance of one class stand
/// where another's is expected; arrays and nullables are peeled
/// pairwise first.
pub(crate) fn note(to: &Type, from: &Type) {
    match (to, from) {
        (Type::Array(t), Type::Array(f)) | (Type::Nullable(t), Type::Nullable(f)) => {
            return note(t, f);
        }
        (Type::Nullable(t), f) => return note(t, f),
        _ => {}
    }
    if class_of(to).is_none_or(|t| class_of(from).is_none_or(|f| f == t)) {
        return;
    }
    let table = TABLE.with(|t| t.borrow().clone());
    if let Some((to, from)) = crossing(&table, to, from) {
        NOTES.with(|n| {
            let mut n = n.borrow_mut();
            let sources = n.crossings.entry(to.to_string()).or_default();
            sources.insert(from.to_string());
        });
    }
}

/// The lines naming each method whose absence refused a crossing.
pub(crate) fn missing_lines() -> Vec<String> {
    NOTES.with(|n| {
        (n.borrow().missing.iter())
            .map(|(to, from, m)| {
                format!("type error: property `{m}` is missing in class `{from}` but required in class `{to}`")
            })
            .collect()
    })
}

/// Hand the round's crossings to the AST the lowering reads.
pub(crate) fn settle(ast: &mut crate::ast::Ast) {
    ast.class_crossings = NOTES.with(|n| n.borrow().crossings.clone());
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

    const N: &str = "class N { x = 1; sum(): number { return this.x + 100; } }\n";

    fn refused(body: &str) {
        let src = format!("{N}{body}");
        assert!(check_src(&src).is_err(), "{src} must be refused");
    }

    fn accepted(body: &str) {
        let src = format!("{N}{body}");
        let r = check_src(&src);
        assert!(r.is_ok(), "{src}: {r:?}");
    }

    #[test]
    fn a_class_without_a_method_the_target_declares_is_refused() {
        let p = "class P { x = 1; local(): number { return 0; } }\n";
        refused(&format!("{p}const n: N = new P();\n"));
        refused(&format!(
            "{p}function rd(v: N): number {{ return v.sum(); }}\nrd(new P());\n"
        ));
        refused(&format!(
            "{p}function mk(): N {{ return new P(); }}\nmk();\n"
        ));
        refused(&format!("{p}const a: N[] = [new P()];\n"));
        refused(&format!("{p}let m: N | null = null;\nm = new P();\n"));
    }

    #[test]
    fn a_class_with_every_method_the_target_declares_is_admitted() {
        // its own method, an inherited one, a field of the name, a
        // subclass, and a name every object inherits from Object.prototype
        accepted("class P { x = 1; sum(): number { return 1; } }\nconst n: N = new P();\n");
        accepted(
            "class B { x = 1; sum(): number { return 2; } }\nclass P extends B {}\n\
             const n: N = new P();\n",
        );
        accepted("class P { x = 1; sum = (): number => 5; }\nconst n: N = new P();\n");
        accepted("class P extends N { y = 2; }\nconst n: N = new P();\n");
        accepted(
            "class Q { x = 1; toString(): string { return \"q\"; } }\n\
             class P { x = 1; }\nconst q: Q = new P();\n",
        );
    }

    #[test]
    fn generic_twins_compare_by_their_methods() {
        let a =
            "class A<T> { v: T; constructor(v: T) { this.v = v; } get(): T { return this.v; } }\n";
        let b = |m: &str| {
            format!(
                "class B<T> {{ v: T; constructor(v: T) {{ this.v = v; }} {m}(): T {{ return this.v; }} }}\n"
            )
        };
        accepted(&format!(
            "{a}{}const x: A<number> = new B<number>(3);\n",
            b("get")
        ));
        refused(&format!(
            "{a}{}const x: A<number> = new B<number>(3);\n",
            b("other")
        ));
    }
}
