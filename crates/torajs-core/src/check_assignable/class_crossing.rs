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
mod elem;
pub(crate) use demote::{alt_method, held, misses_body, stale};
pub(crate) use elem::{class_pair, written_param};

/// The members each class declares itself, and the class tree.
#[derive(Debug, Default)]
pub struct Table {
    /// methods, accessors, and the method under `[Symbol.iterator]`
    /// (spelled `__sym_Symbol_iterator__`; every other symbol key is
    /// installed at run time, under no name a check can compare)
    members: HashMap<String, HashSet<String>>,
    /// the methods among them a call can name
    methods: HashMap<String, HashSet<String>>,
    /// members declared `private` or `protected`, by declaring class
    hidden: HashMap<String, HashSet<String>>,
    parents: HashMap<String, Option<String>>,
    /// classes below a builtin (`extends Error`), whose inherited
    /// members this table does not list
    builtin_below: HashSet<String>,
}

#[derive(Debug, Default)]
struct Notes {
    /// target class → the classes whose instances were admitted there
    crossings: BTreeMap<String, BTreeSet<String>>,
    /// (target, source, member, separate): a refusal for a member the
    /// source lacks, or (`separate`) declares apart from the target's
    /// private or protected one
    missing: BTreeSet<(String, String, String, bool)>,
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
    let mut members: HashMap<String, HashSet<String>> = HashMap::new();
    let enter = |to: &mut HashMap<String, HashSet<String>>, c: &str, m: &str| {
        to.entry(c.to_string()).or_default().insert(m.to_string());
    };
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
        match split_class_method(ast, rest) {
            Some((c, m, true)) => {
                enter(&mut methods, c, m);
                enter(&mut members, c, m);
            }
            Some((c, m, false)) => enter(&mut members, c, m),
            None => {}
        }
    }
    let class_key = |(c, k): &(String, crate::ast::PropKey)| {
        let k = crate::ast::mangle_key(k).into_owned();
        ast.class_parents.contains_key(c).then(|| (c.clone(), k))
    };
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
    }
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
fn crossing<'a>(table: &Table, to: &'a str, from: &'a str) -> Option<(&'a str, &'a str)> {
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
#[inline]
pub(crate) fn methods_fit(
    to: &Type,
    from: &Type,
    class_structs: &HashMap<String, Type>,
) -> Option<bool> {
    if !class_leaf(to) || !class_leaf(from) {
        return None;
    }
    pair_methods_fit(to, from, class_structs)
}

/// Whether `t` is a class type under arrays and nullables: every other
/// pairing (the overwhelming share the assignability rules ask about)
/// leaves the class tests below on this one look.
#[inline]
fn class_leaf(mut t: &Type) -> bool {
    loop {
        match t {
            Type::Array(i) | Type::Nullable(i) => t = i,
            Type::ClassRef(_) => return true,
            _ => return false,
        }
    }
}

fn pair_methods_fit(to: &Type, from: &Type, class_structs: &HashMap<String, Type>) -> Option<bool> {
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
    let (to, from) = crossing(&table, class_of(to)?, class_of(from)?)?;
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
                .any(|c| table.members.get(c).is_some_and(|ms| ms.contains(m)))
            || field(m)
    };
    let mut wanted: Vec<&String> = chain(&table.parents, to)
        .filter_map(|c| table.members.get(c))
        .flatten()
        .collect();
    wanted.sort();
    let refused = match wanted.into_iter().find(|m| !has(m)) {
        Some(m) => (m.clone(), false),
        None => (separate_hidden(&table, (to, from), class_structs)?, true),
    };
    NOTES.with(|n| {
        let note = (to.to_string(), from.to_string(), refused.0, refused.1);
        n.borrow_mut().missing.insert(note);
    });
    Some(false)
}

/// A member declared `private` or `protected` in one of the two chains
/// and not by a class both share, which the other class has too (the
/// target always has its own): a class type is nominal in such a member.
fn separate_hidden(
    table: &Table,
    (to, from): (&str, &str),
    class_structs: &HashMap<String, Type>,
) -> Option<String> {
    let in_chain = |of: &str, c: &str| chain(&table.parents, of).any(|a| a == c);
    let to_has = |k: &str| {
        let declares = |c: &str| table.members.get(c).is_some_and(|ms| ms.contains(k));
        let field = |fs: &[(crate::ast::PropKey, Type)]| fs.iter().any(|(f, _)| f == k);
        chain(&table.parents, to).any(declares)
            || matches!(class_structs.get(to), Some(Type::Struct(fs)) if field(fs))
    };
    let mut found: Vec<&String> = (table.hidden.iter())
        .filter(|(c, _)| in_chain(to, c) != in_chain(from, c))
        .flat_map(|(c, ks)| ks.iter().filter(move |k| in_chain(to, c) || to_has(k)))
        .collect();
    found.sort();
    found.first().map(|k| k.to_string())
}

/// Note an admitted pairing that lets an instance of one class stand
/// where another's is expected, directly or through a value of an
/// interface (every class filling its rows); arrays and nullables are
/// peeled pairwise first.
#[inline]
pub(crate) fn note(to: &Type, from: &Type) {
    if class_leaf(to) && object_leaf(from) {
        note_pair(to, from);
    }
}

/// Whether `t` is a class or object type under arrays and nullables.
#[inline]
fn object_leaf(mut t: &Type) -> bool {
    loop {
        match t {
            Type::Array(i) | Type::Nullable(i) => t = i,
            Type::ClassRef(_) | Type::Struct(_) => return true,
            _ => return false,
        }
    }
}

fn note_pair(to: &Type, from: &Type) {
    match (to, from) {
        (Type::Array(t), Type::Array(f)) | (Type::Nullable(t), Type::Nullable(f)) => {
            return note(t, f);
        }
        (Type::Nullable(t), f) => return note(t, f),
        _ => {}
    }
    let Some(to) = class_of(to) else { return };
    if class_of(from) == Some(to) {
        return;
    }
    let table = TABLE.with(|t| t.borrow().clone());
    let from = match class_of(from) {
        Some(f) if table.parents.contains_key(f) => vec![f.to_string()],
        _ => crate::iface_witness::classes_behind(from),
    };
    for f in from {
        if let Some((to, from)) = crossing(&table, to, &f) {
            NOTES.with(|n| {
                let mut n = n.borrow_mut();
                let sources = n.crossings.entry(to.to_string()).or_default();
                sources.insert(from.to_string());
            });
        }
    }
}

/// The lines naming each method whose absence refused a crossing.
pub(crate) fn missing_lines() -> Vec<String> {
    NOTES.with(|n| {
        (n.borrow().missing.iter())
            .map(|(to, from, m, separate)| {
                let m = shown(m);
                if *separate {
                    format!(
                        "type error: class `{from}` is not assignable to class `{to}`: they have separate declarations of a private or protected property `{m}`"
                    )
                } else {
                    format!(
                        "type error: property `{m}` is missing in class `{from}` but required in class `{to}`"
                    )
                }
            })
            .collect()
    })
}

/// A member as the program spells it: `[Symbol.iterator]` for the
/// method under that well-known symbol.
fn shown(m: &str) -> String {
    match m.strip_prefix("__sym_").and_then(|r| r.strip_suffix("__")) {
        Some(chain) => format!("[{}]", chain.replace('_', ".")),
        None => m.to_string(),
    }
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
        // an array of a class type takes elements as the class does
        refused(&format!("{p}const a: N[] = [];\na.push(new P());\n"));
        refused(&format!(
            "{p}const a: N[] = [];\na.push(new N(), new P());\n"
        ));
        refused(&format!(
            "{p}const a: N[] = [new N()];\na.unshift(new P());\n"
        ));
        refused(&format!("{p}const a: N[] = [new N()];\na[0] = new P();\n"));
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
    fn an_accessor_the_target_declares_is_a_member() {
        // TS2741: `total` is missing in `P`
        refused(
            "class G { x = 1; get total(): number { return 1; } }\n\
             class P { x = 1; }\nconst g: G = new P();\n",
        );
        refused(
            "class G { x = 1; set total(v: number) {} }\n\
             class P { x = 1; }\nconst g: G = new P();\n",
        );
        accepted(
            "class G { x = 1; get total(): number { return 1; } }\n\
             class P { x = 1; get total(): number { return 2; } }\nconst g: G = new P();\n",
        );
        accepted(
            "class G { x = 1; get total(): number { return 1; } }\n\
             class P { x = 1; total = 2; }\nconst g: G = new P();\n",
        );
    }

    #[test]
    fn the_method_under_symbol_iterator_is_a_member() {
        // TS2741: `[Symbol.iterator]` is missing in `P`
        let src = format!(
            "{N}class G {{ x = 1; [Symbol.iterator]() {{}} }}\n\
             class P {{ x = 1; }}\nconst g: G = new P();\n"
        );
        let err = check_src(&src).expect_err("must be refused");
        let line = "property `[Symbol.iterator]` is missing in class `P` but required in class `G`";
        assert!(err.contains(line), "{err}");
    }

    #[test]
    fn a_private_or_protected_member_is_nominal() {
        // TS2322: separate declarations of a private property
        refused("class G { private x = 1; }\nclass P { private x = 1; }\nconst g: G = new P();\n");
        refused(
            "class G { protected x = 1; }\nclass P { protected x = 1; }\nconst g: G = new P();\n",
        );
        // TS2322: private in one type but not in the other
        refused("class G { x = 1; }\nclass P { private x = 1; }\nconst g: G = new P();\n");
        refused("class G { private x = 1; }\nclass P { x = 1; }\nconst g: G = new P();\n");
        // one declaration both share, and a private member only the
        // source has
        accepted(
            "class B { private x = 1; }\nclass G extends B { y = 1; }\n\
             class P extends B { y = 2; }\nconst g: G = new P();\n",
        );
        accepted("class G { y = 1; }\nclass P { y = 1; private z = 2; }\nconst g: G = new P();\n");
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
