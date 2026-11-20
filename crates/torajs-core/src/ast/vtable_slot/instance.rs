//! Which instance of a class chain a vtable row belongs to.
//!
//! A generic chain is one chain per instantiation, the C++ / Rust
//! model: `Box<number>` and `Box<string>` share a slot INDEX but no
//! receiver ever wears rows of both, so a `get` slot answering a
//! float in one and a word in the other is two populations, not a
//! conflict. The population key is the chain's root class plus the
//! root's type arguments the row was minted under, composed down the
//! written heritage (`class A extends Box<number>` keys as
//! `Box<number>`, the same instance as `new Box<number>()`).
//!
//! The arguments are compared as TS types, not as lanes: `f64` and
//! `number` are two widths of one type and `__cls(` / `__fn(` two
//! reprs of one fn type, and an instance of each can sit behind one
//! `Box<number>` receiver. Those stay one population, which is what
//! lets the width and slot passes make them agree.

use std::cell::OnceCell;

use crate::ast::Ast;
use crate::ast::type_ann::kw;
use crate::check_pipeline::{TypeAliasTables, collect_type_alias_tables};

/// Record the type-argument annotations a class factory, chain
/// method or dispatcher instance was minted under, into
/// `Ast::mono_type_args` (a method's own type params follow its
/// class's). The table is empty until monomorphization fills it.
pub(crate) fn record(ast: &mut Ast, generic: &str, mono: &str, arg_anns: &[String]) {
    if ["__new_", "__cm_", "__dispatch_"]
        .iter()
        .any(|p| generic.starts_with(p))
    {
        ast.mono_type_args
            .insert(mono.to_string(), arg_anns.to_vec());
    }
}

/// One instance of a chain: its root class and the root's type
/// arguments (empty for a non-generic root, or when no instance is
/// named), and the two spelled as one population key.
#[derive(Clone)]
pub(crate) struct Instance {
    pub(crate) key: String,
    root: String,
    args: Vec<String>,
}

impl Instance {
    /// The class the instance is keyed at.
    pub(crate) fn root(&self) -> &str {
        &self.root
    }
}

/// Instance keys over one AST, with the alias tables the argument
/// spellings are resolved against built once.
pub(crate) struct InstanceRoots<'a> {
    ast: &'a Ast,
    tables: OnceCell<TypeAliasTables>,
}

impl<'a> InstanceRoots<'a> {
    pub(crate) fn ast(&self) -> &'a Ast {
        self.ast
    }

    pub(crate) fn new(ast: &'a Ast) -> Self {
        InstanceRoots {
            ast,
            tables: OnceCell::new(),
        }
    }

    /// The population of `mono`, a body or factory declared by class
    /// `c` (bare, or carrying the `$$` suffix it was minted under).
    ///
    /// Before monomorphization has minted anything there are no
    /// instances to tell apart, and a generic class's own bodies are
    /// still the one declaration every instance clones: the whole
    /// chain is one population, the root class's. An instance whose
    /// arguments were never recorded falls back the same way.
    pub(crate) fn of(&self, c: &str, mono: &str) -> String {
        self.instance(c, mono).key
    }

    /// [`Self::of`], with the root and arguments kept apart.
    pub(crate) fn instance(&self, c: &str, mono: &str) -> Instance {
        let Some(subst) = self.own_subst(c, mono) else {
            let root = super::hierarchy_root(self.ast, c);
            return Instance {
                key: root.clone(),
                root,
                args: Vec::new(),
            };
        };
        self.up_from(c, subst)
    }

    /// The instance a value of the checked class type `name` is seen
    /// as at its own class: `Sub<any>` stays `Sub<any>` rather than
    /// keying through its heritage, since `Sub`'s own fields are laid
    /// out by its own arguments. `None` for a class with no type
    /// parameters, and for arguments that do not match them.
    pub(crate) fn view(&self, name: &str) -> Option<Instance> {
        let (c, args) = name.strip_suffix('>')?.split_once('<')?;
        let tps = self.ast.class_type_params.get(c)?;
        let args = crate::ast::type_ann::scan::split_top_pipe(args);
        if self.ast.mono_type_args.is_empty() || tps.is_empty() || tps.len() != args.len() {
            return None;
        }
        Some(self.at_class(c, args.iter().map(|a| lane_free(a)).collect()))
    }

    /// The instance the vtable row `row` is at `c`, a class on its
    /// chain: its arguments composed up the written heritage as far as
    /// `c`. `None` when `c` is not on the chain or the row's arguments
    /// were never recorded.
    pub(crate) fn row_at(&self, row: &str, c: &str) -> Option<Instance> {
        let (rc, factory) = match row.split_once("$$") {
            Some((rc, _)) => (rc, format!("__new_{row}")),
            None => (row, row.to_string()),
        };
        let mut subst = self.own_subst(rc, &factory)?;
        let mut cur = rc.to_string();
        for _ in 0..=self.ast.class_parents.len() {
            if cur == c {
                return Some(self.at_class(c, subst.into_iter().map(|(_, a)| a).collect()));
            }
            let p = self.ast.class_parents.get(&cur)?.clone()?;
            subst = crate::ast::accessor_lookup::parent_subst(self.ast, &cur, &p, &subst);
            cur = p;
        }
        None
    }

    /// The instance of class `c` under `args`, keyed at `c` itself.
    fn at_class(&self, c: &str, args: Vec<String>) -> Instance {
        let args: Vec<String> = args.iter().map(|a| self.canon(a)).collect();
        let key = match args.is_empty() {
            true => c.to_string(),
            false => format!("{c}<{}>", args.join(",")),
        };
        Instance {
            key,
            root: c.to_string(),
            args,
        }
    }

    fn tables(&self) -> &TypeAliasTables {
        self.tables
            .get_or_init(|| collect_type_alias_tables(self.ast))
    }

    /// `c`'s instance under `subst` (its type params bound), composed
    /// up the written heritage to the root.
    fn up_from(&self, c: &str, mut subst: Vec<(String, String)>) -> Instance {
        let ast = self.ast;
        let mut cur = c.to_string();
        let mut hops = ast.class_parents.len() + 1;
        while let Some(p) = ast.class_parents.get(&cur).and_then(|p| p.clone()) {
            subst = crate::ast::accessor_lookup::parent_subst(ast, &cur, &p, &subst);
            cur = p;
            hops -= 1;
            if hops == 0 {
                break;
            }
        }
        let args: Vec<String> = subst.iter().map(|(_, a)| self.canon(a)).collect();
        let key = match args.is_empty() {
            true => cur.clone(),
            false => format!("{cur}<{}>", args.join(",")),
        };
        Instance {
            key,
            root: cur,
            args,
        }
    }

    /// The population of a vtable row, named by class (`Box`, `A`)
    /// or by instance (`Box$$_f64`, whose factory is `__new_Box$$_f64`).
    pub(crate) fn of_row(&self, row: &str) -> Instance {
        match row.split_once("$$") {
            Some((c, _)) => self.instance(c, &format!("__new_{row}")),
            None => self.instance(row, row),
        }
    }

    /// Two distinct instances of one generic root that a receiver can
    /// hold both of.
    pub(crate) fn shared(&self, a: &Instance, b: &Instance) -> bool {
        a.key != b.key && a.root == b.root && !self.apart(a, b)
    }

    /// Whether no receiver can hold an instance of both: two instances
    /// of one generic root with some argument that fits the other's
    /// in neither direction. TS instantiations are covariant, so a
    /// `Box<any>` (or `Box<number | string>`) receiver holds a
    /// `Box<number>` instance and is not apart from it; an argument
    /// that does not resolve is never proof of anything.
    pub(crate) fn apart(&self, a: &Instance, b: &Instance) -> bool {
        if a.root != b.root || a.args.is_empty() || a.args.len() != b.args.len() {
            return false;
        }
        let t = self.tables();
        let resolve = |s: &str| {
            crate::check_type_ann::resolve_type_ann_full(s, &t.aliases, &[], &t.generic_alias_decls)
        };
        let fits = |to: &crate::check::Type, from: &crate::check::Type| {
            crate::check_assignable::is_assignable_to_resolved(
                to,
                from,
                &t.class_structs,
                &t.aliases,
                &t.generic_alias_decls,
            )
        };
        a.args.iter().zip(&b.args).any(|(x, y)| {
            matches!((resolve(x), resolve(y)), (Some(x), Some(y)) if !fits(&x, &y) && !fits(&y, &x))
        })
    }

    /// `c`'s type params bound to the instance's arguments; empty for
    /// a class with none. `None` when there is no instance to name.
    fn own_subst(&self, c: &str, mono: &str) -> Option<Vec<(String, String)>> {
        let ast = self.ast;
        if ast.mono_type_args.is_empty() {
            return None;
        }
        let tps = ast.class_type_params.get(c).map_or(&[][..], Vec::as_slice);
        if tps.is_empty() {
            return Some(Vec::new());
        }
        let anns = ast.mono_type_args.get(mono)?;
        Some(
            tps.iter()
                .zip(anns)
                .map(|(tp, a)| (tp.clone(), lane_free(a)))
                .collect(),
        )
    }

    /// One spelling per TS type: an alias, `Array<T>` and `T[]` name
    /// the same argument. A spelling that does not resolve (a class,
    /// a type parameter) is its own.
    pub(crate) fn canon(&self, ann: &str) -> String {
        let t = self.tables();
        crate::check_type_ann::resolve_type_ann_full(ann, &t.aliases, &[], &t.generic_alias_decls)
            .map_or_else(
                || ann.to_string(),
                |ty| crate::check_type_to_ann::type_to_ann(&ty),
            )
    }
}

/// The TS type a lane annotation spells: the `f64` width of `number`,
/// the bare-fn repr of a closure type.
pub(crate) fn lane_free(ann: &str) -> String {
    match ann {
        "f64" => kw::number(),
        _ => super::bare_repr(ann),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Box<T>`, `Loud<T> extends Box<T>`, `A extends Box<number>`,
    /// `S extends Box<string>`, `Plain` with no type params.
    fn chain() -> Ast {
        let mut ast = Ast::default();
        for (c, p) in [
            ("Box", None),
            ("Loud", Some("Box")),
            ("A", Some("Box")),
            ("S", Some("Box")),
            ("Plain", None),
        ] {
            ast.class_parents
                .insert(c.to_string(), p.map(str::to_string));
        }
        for c in ["Box", "Loud"] {
            ast.class_type_params
                .insert(c.to_string(), vec!["T".to_string()]);
        }
        for (c, a) in [("Loud", "T"), ("A", "number"), ("S", "string")] {
            ast.class_parent_type_args
                .insert(c.to_string(), vec![a.to_string()]);
        }
        for (m, a) in [
            ("__new_Box$$_f64", "f64"),
            ("__new_Box$$_string", "string"),
            ("__cm_Box__get$$_f64", "f64"),
            ("__cm_Box__get$$_number", "number"),
            ("__cm_Box__get$$_string", "string"),
            ("__cm_Loud__get$$_f64", "f64"),
            ("__cm_Loud__get$$_string", "string"),
            ("__cm_Box__get$$anywv", "any"),
            ("__cm_Box__run$$_c", "__cls(number)->(number)"),
            ("__cm_Box__run$$_f", "__fn(number)->(number)"),
        ] {
            ast.mono_type_args
                .insert(m.to_string(), vec![a.to_string()]);
        }
        ast
    }

    #[test]
    fn two_instances_of_one_root_are_two_populations() {
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        assert_eq!(r.of("Box", "__cm_Box__get$$_f64"), "Box<number>");
        assert_eq!(r.of("Box", "__cm_Box__get$$_string"), "Box<string>");
        assert_eq!(r.of("Box", "__cm_Box__get$$anywv"), "Box<any>");
    }

    #[test]
    fn two_widths_of_one_type_are_one_instance() {
        // a float and an integer `Box<number>` can sit behind one
        // receiver, so their rows stay where the width pass can make
        // them agree
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        assert_eq!(
            r.of("Box", "__cm_Box__get$$_f64"),
            r.of("Box", "__cm_Box__get$$_number")
        );
        assert_eq!(
            r.of("Box", "__cm_Box__run$$_c"),
            r.of("Box", "__cm_Box__run$$_f")
        );
    }

    #[test]
    fn a_subclass_instance_keys_through_its_heritage() {
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        assert_eq!(r.of("Loud", "__cm_Loud__get$$_f64"), "Box<number>");
        assert_eq!(r.of("Loud", "__cm_Loud__get$$_string"), "Box<string>");
        assert_eq!(r.of("A", "__cm_A__get"), "Box<number>");
        assert_eq!(r.of("S", "__cm_S__get"), "Box<string>");
    }

    #[test]
    fn a_vtable_row_keys_through_its_factory() {
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        assert_eq!(r.of_row("Box$$_f64").key, "Box<number>");
        assert_eq!(r.of_row("Box$$_string").key, "Box<string>");
        assert_eq!(r.of_row("A").key, "Box<number>");
        assert_eq!(r.of_row("Plain").key, "Plain");
    }

    #[test]
    fn only_instances_no_receiver_holds_both_of_are_apart() {
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        let num = r.instance("Box", "__cm_Box__get$$_f64");
        let s = r.instance("Box", "__cm_Box__get$$_string");
        let any = r.instance("Box", "__cm_Box__get$$anywv");
        assert!(r.apart(&num, &s));
        // a `Box<any>` receiver holds either
        assert!(!r.apart(&any, &num));
        assert!(!r.apart(&s, &any));
        assert!(!r.apart(&num, &r.of_row("A")));
        // an argument-less key is never proof
        assert!(!r.apart(&r.of_row("Plain"), &r.of_row("Plain")));
    }

    #[test]
    fn a_generic_original_and_an_unminted_program_fall_back_to_the_root() {
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        assert_eq!(r.of("Loud", "__cm_Loud__get"), "Box");
        let mut pre = chain();
        pre.mono_type_args.clear();
        let r = InstanceRoots::new(&pre);
        assert_eq!(r.of("A", "__cm_A__get"), "Box");
        assert_eq!(r.of("Box", "__cm_Box__get$$_f64"), "Box");
    }

    #[test]
    fn a_view_keys_at_its_own_class() {
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        assert_eq!(r.view("Box<any>").unwrap().key, "Box<any>");
        assert_eq!(r.view("Loud<f64>").unwrap().key, "Loud<number>");
        assert!(r.view("A").is_none());
        assert!(r.view("Plain").is_none());
    }

    #[test]
    fn a_row_is_seen_at_each_class_of_its_chain() {
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        assert_eq!(r.row_at("A", "A").unwrap().key, "A");
        assert_eq!(r.row_at("A", "Box").unwrap().key, "Box<number>");
        assert_eq!(r.row_at("Box$$_f64", "Box").unwrap().key, "Box<number>");
        assert!(r.row_at("A", "Loud").is_none());
        // a row seen at a class is one population with a view of it
        let any = r.view("Box<any>").unwrap();
        let num = r.row_at("A", "Box").unwrap();
        assert!(r.shared(&any, &num));
        assert!(!r.apart(&any, &num));
    }
}
