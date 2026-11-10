//! The fields a typed store leaves holding a value of another kind,
//! keyed by the class of the store's receiver.
//!
//! A typed store `a.x = v` of an any-lane value, whose receiver the
//! checker knows as an instance of class `A`, writes only cells a value
//! of type `A` can hold: `A`'s own instances, those of the classes below
//! it, and those of the classes admitted into one of them
//! (`check_assignable::class_crossing`). A typed read through a value of
//! class type `B` meets what that store left only when a value of type
//! `A` and one of type `B` can hold an instance of the same class. A
//! store through any other receiver (an object type, an interface, the
//! any lane, `Reflect.set`, a delete) is keyed by the name alone, and so
//! is every store once some value of no known class was admitted into a
//! class type: such a value may be an instance of any class.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::{ShadowedNames, SlotKind};
use crate::ast::Ast;
use crate::check::Type;

/// The census of the class-keyed stores `pairs`, (class, name) each,
/// and what the checker has noted stands behind a class type: nothing
/// in a program that declares no class.
#[inline]
pub(super) fn of(pairs: &HashSet<(String, String)>) -> (Classed, Admitted) {
    match crate::check_assignable::class_open::active() {
        false => Default::default(),
        true => (Classed::of(pairs), Admitted::noted()),
    }
}

/// What may stand behind a class type: whether a value of no known
/// class was admitted into one, and the crossings between classes. A
/// census carries what the checker had noted when it ran, so a run
/// seeded with it answers its reads as the run that found it would by
/// its end.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Admitted {
    open: bool,
    crossings: BTreeMap<String, BTreeSet<String>>,
}

impl Admitted {
    fn noted() -> Self {
        let (open, crossings) = crate::check_assignable::class_open::seen();
        Admitted { open, crossings }
    }

    pub(super) fn is_subset(&self, other: &Admitted) -> bool {
        (!self.open || other.open)
            && (self.crossings.iter())
                .all(|(to, fs)| other.crossings.get(to).is_some_and(|o| fs.is_subset(o)))
    }

    pub(super) fn extend(&mut self, other: Admitted) {
        self.open |= other.open;
        for (to, fs) in other.crossings {
            self.crossings.entry(to).or_default().extend(fs);
        }
    }

    /// Whether it is open, and how many crossings it names: within one
    /// round both only grow, so equal sizes mean equal contents.
    fn size(&self) -> (bool, usize) {
        (self.open, self.crossings.values().map(BTreeSet::len).sum())
    }
}

/// The names written by a typed store into an instance of a class, with
/// the classes they were written through.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Classed(HashMap<String, BTreeSet<String>>);

impl Classed {
    /// The user-named members of `pairs`, (class, name) each.
    fn of(pairs: &HashSet<(String, String)>) -> Self {
        let mut by_name: HashMap<String, BTreeSet<String>> = HashMap::new();
        for (c, n) in pairs.iter().filter(|(_, n)| !n.starts_with("__")) {
            by_name.entry(n.clone()).or_default().insert(c.clone());
        }
        Classed(by_name)
    }

    /// The classes the member `name` was written through.
    pub(super) fn of_name(&self, name: &str) -> impl Iterator<Item = &str> {
        self.0.get(name).into_iter().flatten().map(String::as_str)
    }

    pub(crate) fn has_name(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub(super) fn is_subset(&self, other: &Classed) -> bool {
        (self.0.iter()).all(|(n, cs)| other.0.get(n).is_some_and(|o| cs.is_subset(o)))
    }

    pub(super) fn extend(&mut self, other: Classed) {
        for (n, cs) in other.0 {
            self.0.entry(n).or_default().extend(cs);
        }
    }
}

/// The classes a value of each class type may hold, kept while what the
/// checker noted and what the census carries stay the same size.
#[derive(Default)]
pub(crate) struct HeldMemo(RefCell<Memo>);

#[derive(Default)]
struct Memo {
    version: Option<((bool, usize), (bool, usize))>,
    held: Held,
    // the sizes stand for the contents only while each carried set
    // holds the one before it
    #[cfg(debug_assertions)]
    carried: Admitted,
}

/// The classes a value of each class type may hold under `now`,
/// gathered as reads ask.
#[derive(Default)]
struct Held {
    now: Admitted,
    held: HashMap<String, BTreeSet<String>>,
}

impl Held {
    /// What the checker has noted by now, with `carried`.
    fn noted_with(carried: &Admitted) -> Self {
        let mut now = Admitted::noted();
        now.extend(carried.clone());
        Held {
            now,
            held: HashMap::new(),
        }
    }

    /// Whether a value of class type `read` and one of class type
    /// `write` can hold an instance of the same class.
    fn meet(&mut self, parents: &HashMap<String, Option<String>>, rw: [&str; 2]) -> bool {
        if self.now.open {
            return true;
        }
        for c in rw {
            if !self.held.contains_key(c) {
                let held =
                    crate::check_assignable::class_crossing::held(parents, &self.now.crossings, c);
                self.held.insert(c.to_string(), held);
            }
        }
        let [read, write] = rw.map(|c| &self.held[c]);
        write.iter().any(|c| read.contains(c))
    }
}

impl HeldMemo {
    /// [`Held::meet`] under what the checker has noted by now and
    /// `carried`.
    fn meet(
        &self,
        parents: &HashMap<String, Option<String>>,
        carried: &Admitted,
        rw: [&str; 2],
    ) -> bool {
        let mut m = self.0.borrow_mut();
        #[cfg(debug_assertions)]
        debug_assert!(m.carried.is_subset(carried));
        let version = (crate::check_assignable::class_open::size(), carried.size());
        if m.version != Some(version) {
            *m = Memo {
                version: Some(version),
                held: Held::noted_with(carried),
                #[cfg(debug_assertions)]
                carried: carried.clone(),
            };
        }
        m.held.meet(parents, rw)
    }
}

impl ShadowedNames {
    /// [`ShadowedNames::may_mistype`] for a read through a value of the
    /// class type `class` ([`key`]), under what this census and the
    /// checker by now have noted stands behind class types.
    pub(crate) fn may_mistype_in(
        &self,
        (name, slot): (&str, SlotKind),
        class: &str,
        (parents, memo): (&HashMap<String, Option<String>>, &HeldMemo),
    ) -> bool {
        let meets = |w: &str| memo.meet(parents, &self.admitted, [class, w]);
        self.mistypes(name, slot, &meets)
    }
}

/// The class a receiver typed `t` keys its stores and reads by: a
/// declared class with no type parameters. Every other receiver keys by
/// the name alone.
pub(crate) fn key<'t>(ast: &Ast, t: Option<&'t Type>) -> Option<&'t str> {
    let mut t = t?;
    while let Type::Nullable(inner, _) = t {
        t = inner;
    }
    let Type::ClassRef(c) = t else { return None };
    plain(ast, c).then_some(c.as_str())
}

/// Whether `c` is a declared class with no type parameters.
pub(crate) fn plain(ast: &Ast, c: &str) -> bool {
    ast.class_parents.contains_key(c)
        && ast.class_type_params.get(c).is_some_and(|ps| ps.is_empty())
        && !c.contains(['<', '$'])
}

/// For each member a class-keyed store of `classed` writes, the classes
/// ([`key`]) a typed read through a value of whose type can meet such a
/// store, under what `admitted` says stands behind a class type and what
/// the checker has noted by now.
pub(super) fn reached_reads(
    ast: &Ast,
    classed: &Classed,
    admitted: &Admitted,
) -> HashMap<String, HashSet<String>> {
    // nothing the checker notes changes while the census runs
    let mut held = Held::noted_with(admitted);
    let readers: Vec<&str> = (ast.class_parents.keys())
        .map(String::as_str)
        .filter(|c| plain(ast, c))
        .collect();
    let mut out = HashMap::with_capacity(classed.0.len());
    for (name, writers) in &classed.0 {
        let mut meets =
            |r: &str| (writers.iter()).any(|w| held.meet(&ast.class_parents, [r, w.as_str()]));
        let reached = (readers.iter()).filter(|r| meets(r));
        out.insert(name.clone(), reached.map(|r| r.to_string()).collect());
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::ast::Expr;
    use crate::check::Type;

    const AB: &str = "class A { x: number; constructor(x: number) { this.x = x; } }\n\
                      class B { x: number; constructor(x: number) { this.x = x; } }\n\
                      const v: any = JSON.parse(\"1\");\n";

    /// The checked type of each `<ident>.x` read of `src`, by the ident.
    fn reads(src: &str) -> Vec<(String, Type)> {
        let src = format!("{AB}{src}");
        let tokens = crate::lexer::tokenize(&src).expect("tokenize");
        let mut ast = crate::parser::parse(&src, &tokens).expect("parse");
        crate::ast::desugar_classes(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        let (_, types) = crate::check::check_with_types(&ast).expect("check");
        let mut out = Vec::new();
        for (i, e) in ast.exprs.iter().enumerate() {
            if let Expr::Member { obj, name } = e
                && name == "x"
                && let Expr::Ident(n) = ast.get_expr(*obj)
                && let Some(t) = types.get(&crate::ast::ExprId(i as u32))
            {
                out.push((n.to_string(), t.clone()));
            }
        }
        out
    }

    fn read(src: &str, ident: &str) -> Type {
        let rs = reads(src);
        let mut ts = rs.iter().filter(|(n, _)| n == ident).map(|(_, t)| t);
        let t = ts
            .next()
            .unwrap_or_else(|| panic!("no read of {ident}.x: {rs:?}"));
        assert!(ts.all(|u| u == t), "{rs:?}");
        t.clone()
    }

    #[test]
    fn a_store_into_one_class_leaves_an_unrelated_class_typed() {
        let src = "const a = new A(v);\nconst b = new B(1);\nconsole.log(a.x, b.x);\n";
        assert_eq!(read(src, "a"), Type::Any);
        assert_eq!(read(src, "b"), Type::Number);
    }

    /// The census the lowering reads after checking (`may_shadow_in`).
    fn settled(src: &str) -> crate::ast::AccessorFieldNames {
        let src = format!("{AB}{src}");
        let tokens = crate::lexer::tokenize(&src).expect("tokenize");
        let mut ast = crate::parser::parse(&src, &tokens).expect("parse");
        crate::ast::desugar_classes(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        let artifacts = crate::check::check_with_arity(&ast).expect("check");
        artifacts.5.mono_ast.accessor_field_names
    }

    /// A typed read or store through another class type keeps its bare
    /// slot access unless the two types can hold an instance of one class.
    #[test]
    fn a_store_into_one_class_leaves_another_class_unguarded() {
        let n = settled("const a = new A(v);\nconst b = new B(1);\nconsole.log(a.x, b.x);\n");
        assert!(n.may_shadow_in("x", true, || Some("A")));
        assert!(!n.may_shadow_in("x", true, || Some("B")));
        assert!(n.may_shadow("x", true));
        let n = settled("const n: B = new A(v);\nconsole.log(n.x);\n");
        assert!(n.may_shadow_in("x", true, || Some("B")));
        let n = settled("const a = new A(v);\nconst b: B = v;\nconsole.log(a.x, b.x);\n");
        assert!(n.may_shadow_in("x", true, || Some("B")));
    }

    /// An interface's back-edge closes as a placeholder naming no class:
    /// an instance passed through it reaches a read through another
    /// class type, and the back-edge alone reaches nothing.
    #[test]
    fn an_interface_placeholder_carries_an_instance_between_classes() {
        let cd = "interface N { s: string; next: N | null }\n\
                  class C { s: string; next: N | null; constructor(s: any) { this.s = s; this.next = null; } }\n\
                  class D { s: string; next: N | null; constructor() { this.s = \"d\"; this.next = null; } }\n\
                  function r(p: D): string { return p.s; }\n";
        let n = settled(&format!(
            "{cd}const c = new C(v);\nconsole.log(r(new D()), c.s);\n"
        ));
        assert!(n.may_shadow_in("s", false, || Some("C")));
        assert!(!n.may_shadow_in("s", false, || Some("D")));
        let flow = "const h: N = { s: \"h\", next: new C(v) };\nconsole.log(r(h.next!));\n";
        let n = settled(&format!("{cd}{flow}"));
        assert!(n.may_shadow_in("s", false, || Some("D")));
    }

    #[test]
    fn a_store_reaches_the_classes_above_below_and_crossing() {
        let sub = "class S extends A { y = 1; }\n";
        let src =
            format!("{sub}const s = new S(1);\nconst p: A = s;\np.x = v;\nconsole.log(s.x);\n");
        assert_eq!(read(&src, "s"), Type::Any);
        let src = format!("{sub}const s = new S(v);\nconst p: A = s;\nconsole.log(p.x);\n");
        assert_eq!(read(&src, "p"), Type::Any);
        let src = "const n: B = new A(v);\nconsole.log(n.x);\n";
        assert_eq!(read(src, "n"), Type::Any);
        let src = "const n: B = new B(1);\nconst p: A = n;\np.x = v;\nconsole.log(n.x);\n";
        assert_eq!(read(src, "n"), Type::Any);
    }

    /// A method run on an instance of another class runs as its
    /// receiver-polymorphic twin, whose `this.x = w` is a store through
    /// the any lane: keyed by the name, it reaches every class.
    #[test]
    fn a_method_run_on_an_instance_of_another_class_reaches_it() {
        let c = "class C { x: number = 1; setX(w: any) { this.x = w; } }\nconst b = new B(1);\n";
        let src = format!("{c}new C().setX(v);\nconsole.log(b.x);\n");
        assert_eq!(read(&src, "b"), Type::Number);
        let rebinds = [
            "C.prototype.setX.call(b, v);",
            "C.prototype.setX.apply(b, [v]);",
            "C.prototype.setX.bind(b)(v);",
            "Reflect.apply(C.prototype.setX, b, [v]);",
            "Object.setPrototypeOf(b, C.prototype);\n(b as any).setX(v);",
            "(b as any).setX = C.prototype.setX;\n(b as any).setX(v);",
        ];
        for rebind in rebinds {
            let src = format!("{c}{rebind}\nconsole.log(b.x);\n");
            assert_eq!(read(&src, "b"), Type::Any, "{rebind}");
        }
    }

    /// A call through `P` runs `Q`'s method, which declares a parameter
    /// of another class than `P`'s does.
    #[test]
    fn a_crossing_whose_methods_disagree_reaches_every_class() {
        let pq = |q: &str| {
            format!(
                "class P {{ m(a: A): void {{}} }}\nclass Q {{ m(a: {q}): void {{ a.x = v; }} }}\n\
                 const p: P = new Q();\nconst n = new A(1);\nconst b = new B(1);\n\
                 console.log(n.x, b.x);\n"
            )
        };
        assert_eq!(read(&pq("B"), "n"), Type::Any);
        assert_eq!(read(&pq("A"), "b"), Type::Number);
    }

    /// `(s.x as any)++` on a `string` field stores a number keyed by the
    /// class: an unrelated class's field of the name keeps its type, a
    /// structural view of the instance reads `any` (and, once a class
    /// instance flows into an object type, so does every class's).
    #[test]
    fn an_asserted_update_of_a_class_field_reaches_its_class_only() {
        let st = "class S { x: string = \"1\"; }\nclass T { x: string = \"a\"; }\n\
                  const s = new S();\nconst t = new T();\n(s.x as any)++;\n";
        let src = format!("{st}console.log(s.x, t.x);\n");
        assert_eq!(read(&src, "s"), Type::Any);
        assert_eq!(read(&src, "t"), Type::String);
        let src = format!("{st}const o: {{ x: string }} = s;\nconsole.log(o.x);\n");
        assert_eq!(read(&src, "o"), Type::Any);
    }

    #[test]
    fn a_value_of_no_known_class_in_a_class_type_reaches_every_class() {
        let src = "const a = new A(v);\nconst b: B = v;\nconsole.log(a.x, b.x);\n";
        assert_eq!(read(src, "b"), Type::Any);
        let src = "const a = new A(v);\nconst o: { x: number } = a;\nconst b = o as B;\n\
                   console.log(b.x);\n";
        assert_eq!(read(src, "b"), Type::Any);
    }
}
