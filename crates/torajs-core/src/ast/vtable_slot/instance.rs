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

use crate::ast::{Ast, PropKey};
use crate::check::Type;
use crate::check_pipeline::{TypeAliasTables, collect_type_alias_tables};
use crate::check_type_ann::{expand_instantiation_full, resolve_type_ann_full};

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

/// Instance keys over one AST, with the alias tables the argument
/// spellings are resolved against built once.
pub(crate) struct InstanceRoots<'a> {
    ast: &'a Ast,
    tables: OnceCell<TypeAliasTables>,
}

impl<'a> InstanceRoots<'a> {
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

    /// The instance a value of the checked class type `name` belongs
    /// to: a generic instantiation (`Box<any>`, `Loud<number>`) keys
    /// through its written arguments, a plain class as its row does.
    pub(crate) fn of_ref(&self, name: &str) -> Instance {
        let Some((c, args)) = name.strip_suffix('>').and_then(|n| n.split_once('<')) else {
            return self.of_row(name);
        };
        let tps = self
            .ast
            .class_type_params
            .get(c)
            .map_or(&[][..], Vec::as_slice);
        let args = crate::check_type_ann::split_top_pipe(args);
        if self.ast.mono_type_args.is_empty() || tps.len() != args.len() {
            return self.of_row(c);
        }
        let subst = tps
            .iter()
            .zip(args)
            .map(|(tp, a)| (tp.clone(), lane_free(a)))
            .collect();
        self.up_from(c, subst)
    }

    /// The root's fields as the instance `i` types them, in layout
    /// order; `None` for a key with no arguments or one that does not
    /// resolve.
    pub(crate) fn fields(&self, i: &Instance) -> Option<Vec<(PropKey, Type)>> {
        if i.args.is_empty() {
            return None;
        }
        let t = self.tables();
        let ann = format!("{}<{}>", i.root, i.args.join("|"));
        match expand_instantiation_full(&ann, &t.aliases, &[], &t.generic_alias_decls)? {
            Type::Struct(f) => Some(f.to_vec()),
            _ => None,
        }
    }

    /// Whether two instances of one root lay some argument out in
    /// different registers or slots (`Box<number>`'s float against
    /// `Box<any>`'s boxed value): a body of one entered with the
    /// other's values reads the wrong bits.
    pub(crate) fn laid_apart(&self, a: &Instance, b: &Instance) -> bool {
        a.root == b.root
            && a.args.len() == b.args.len()
            && a.args.iter().zip(&b.args).any(|(x, y)| {
                let t = self.tables();
                let r = |s: &str| {
                    resolve_type_ann_full(s, &t.aliases, &[], &t.generic_alias_decls)
                        .map(|t| repr(&t))
                };
                r(x) != r(y)
            })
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
        let t = self
            .tables
            .get_or_init(|| collect_type_alias_tables(self.ast));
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
        let t = self
            .tables
            .get_or_init(|| collect_type_alias_tables(self.ast));
        crate::check_type_ann::resolve_type_ann_full(ann, &t.aliases, &[], &t.generic_alias_decls)
            .map_or_else(
                || ann.to_string(),
                |ty| crate::check_type_to_ann::type_to_ann(&ty),
            )
    }
}

/// How a value of `t` sits in a slot or register: a float, a boolean,
/// a string, a boxed value of any kind, or a pointer to a cell.
/// `undefined` beside a scalar keeps the scalar's slot (its sentinel).
pub(crate) fn repr(t: &Type) -> char {
    match t {
        Type::Number | Type::Literal(crate::check::Lit::Num(_)) => 'n',
        Type::Boolean | Type::Literal(crate::check::Lit::Bool(_)) => 'b',
        Type::String | Type::Literal(crate::check::Lit::Str(_)) => 's',
        Type::Any | Type::Union(_) => 'a',
        Type::Nullable(t) => repr(t),
        _ => 'p',
    }
}

/// The TS type a lane annotation spells: the `f64` width of `number`,
/// the bare-fn repr of a closure type.
pub(super) fn lane_free(ann: &str) -> String {
    match ann {
        "f64" => "number".to_string(),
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
    fn a_checked_class_type_keys_through_its_written_arguments() {
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        assert_eq!(r.of_ref("Box<any>").key, "Box<any>");
        assert_eq!(r.of_ref("Loud<number>").key, "Box<number>");
        assert_eq!(r.of_ref("A").key, "Box<number>");
    }

    #[test]
    fn instances_lay_apart_only_on_another_repr() {
        let ast = chain();
        let r = InstanceRoots::new(&ast);
        let num = r.of_ref("Box<number>");
        assert!(r.laid_apart(&r.of_ref("Box<any>"), &num));
        assert!(r.laid_apart(&num, &r.of_ref("Box<string>")));
        // two widths of `number`, and a subclass of the same instance
        assert!(!r.laid_apart(&num, &r.of_row("Box$$_f64")));
        assert!(!r.laid_apart(&num, &r.of_row("A")));
    }
}
