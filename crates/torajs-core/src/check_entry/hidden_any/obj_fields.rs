//! Fields of a class or a declared object type, declared with an object
//! or a function type, that are stored an `any` value.
//!
//! `h.c = raw` with `raw: any` and `class H { c: C }` stores what `raw`
//! holds (§10.1.9 OrdinarySet, §10.1.6.3 stores the value as it is): a
//! dynamic object, an instance of another class, a number. A field slot
//! laid out by the annotation reads the value at `C`'s offsets, so the
//! value would have to be copied into the layout or rejected, and
//! neither is what the program says. The field is respelled `any` for
//! the rounds after the first, as a return is (`super::obj_rets`): the
//! round that checks the program as written still holds every read and
//! store to the declared type, and the field's slot holds the value of
//! any kind as it is.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use super::inlobj_fields;
use super::retypable::ObjectTypes;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, PropKey, Stmt};
use crate::ast_throw_info::{class_of, unalias, written_ann};
use crate::check::Type;
use crate::check_monomorph::MonoOutput;
use crate::check_monomorph::spans::{Source, Span};

/// A field: its class and its name.
type Field = (String, PropKey);

/// The classes whose receivers a field name is stored an `any` value
/// through, or `None` when one of the receivers is of another type.
pub(super) type Owners = Option<HashSet<String>>;

/// The fields of a program's classes and declared object types declared
/// with an object type (`super::retypable::object_ann`) or a function
/// type, and the names a store can widen one through: what every check
/// round asks again of the stores of a value of any kind (`o.f = v` or
/// `o["f"] = v`) with its own types. Bindings resolve by name,
/// and every annotation a name is written with counts, so a same-named
/// binding elsewhere can widen a field too, which costs the typed lane,
/// never an answer. A generic body is checked only in its
/// specializations, so the stores of the specializations a call of the
/// program reaches are read off each round's mono program; the all-`any`
/// instances minted ahead of any call are read only when one reaches
/// them, or a store of a type parameter would widen the field in a
/// program that never stores a value of any kind.
pub(super) struct FieldStores {
    objects: ObjectTypes,
    held: HashSet<Field>,
    /// the names of the held fields and of the held members of every
    /// object type literal an annotation of the program spells: a store
    /// naming none of them widens nothing through a written annotation
    names: HashSet<PropKey>,
    /// the annotations of the annotated bindings, by name, read off the
    /// program the first time a store's receiver is not a class
    /// instance; the program is always the one the stores were read `of`
    anns: OnceCell<HashMap<String, Vec<String>>>,
}

/// `o.f = v`, or `o["f"] = v` with a literal key that is not an
/// identifier (an identifier-shaped one parses as a member).
struct Store {
    obj: ExprId,
    value: ExprId,
    name: PropKey,
    /// written as a literal-key index: a store to the field only when the
    /// receiver is typed an object, as lowering decides it
    keyed: bool,
}

impl Store {
    /// The store `e` is, when it writes a field by name.
    fn of(ast: &Ast, e: ExprId) -> Option<Store> {
        let Expr::Assign { target, value } = ast.get_expr(e) else {
            return None;
        };
        let (obj, name, keyed) = match ast.get_expr(*target) {
            Expr::Member { obj, name } => (*obj, PropKey::from(name), false),
            Expr::Index { obj, index } => match crate::ast::literal_prop_key(ast, *index) {
                Some(key) if key.as_str().is_some() => (*obj, key, true),
                _ => return None,
            },
            _ => return None,
        };
        Some(Store {
            obj,
            value: *value,
            name,
            keyed,
        })
    }
}

impl FieldStores {
    pub(super) fn of(ast: &Ast) -> Self {
        let objects = ObjectTypes::of(ast);
        let mut held = HashSet::new();
        for s in &ast.stmts {
            let Stmt::TypeDecl { name, fields, .. } = s else {
                continue;
            };
            for (k, ann) in fields {
                if objects.held(ann) {
                    held.insert((name.clone(), k.clone()));
                }
            }
        }
        let mut names: HashSet<PropKey> = held.iter().map(|(_, k)| k.clone()).collect();
        // a member of an object type literal is a field of a type with no
        // name; an alias's target and a declared type's field are what a
        // receiver's annotation is followed to
        crate::ast::walk_stmts(&ast.stmts, &mut |s| match s {
            Stmt::LetDecl {
                type_ann: Some(a), ..
            } => inlobj_fields::held_names(&objects, a, &mut names),
            Stmt::FnDecl { params, .. } => {
                for a in params.iter().filter_map(|p| p.type_ann.as_deref()) {
                    inlobj_fields::held_names(&objects, a, &mut names);
                }
            }
            Stmt::TypeDecl { fields, .. } => {
                for (_, a) in fields {
                    inlobj_fields::held_names(&objects, a, &mut names);
                }
            }
            _ => {}
        });
        FieldStores {
            objects,
            held,
            names,
            anns: OnceCell::new(),
        }
    }

    /// The names of the fields some store hands a value `types` types
    /// `any`, of the stores `writes` lists (every store of the program
    /// handed a value `types` types `any`): a held field of the class `o` is an instance of, a member
    /// of `o`'s object type declared with an object or a function type,
    /// or a held field of the type a binding `o` is annotated with. The
    /// stores read are those of the specializations
    /// `mono` holds that a call of the program reaches. A field widened
    /// is widened under its name in every held type and object type
    /// literal ([`retype`]): a subclass shares its parent's slots, and
    /// an object of one type is handed as it is to a slot of another type
    /// its shape fits (a class instance to a parameter of a declared
    /// object type, an interface to its parent's), so a reader through
    /// any of them reads the slot the store wrote.
    pub(super) fn found(
        &self,
        ast: &Ast,
        types: &HashMap<ExprId, Type>,
        mono: &MonoOutput,
        writes: &[ExprId],
    ) -> HashMap<PropKey, Owners> {
        let mut names: HashMap<PropKey, Owners> = HashMap::new();
        for e in writes {
            if let Some(store) = Store::of(ast, *e) {
                self.take(ast, (ast, types), &store, &mut names);
            }
        }
        let at = &mono.mono_ast;
        let reached = |s: &Span| s.source == Source::Generic && mono.specs.needed(&s.name);
        for e in mono.specs.exprs(reached) {
            if let Some(store) = Store::of(at, e) {
                self.take(ast, (at, types), &store, &mut names);
            }
        }
        names
    }

    /// Add the name `store` writes to `names` when it hands a value of
    /// any kind to a field it holds; `at` is the program the store is in.
    fn take(
        &self,
        ast: &Ast,
        (at, types): (&Ast, &HashMap<ExprId, Type>),
        store: &Store,
        names: &mut HashMap<PropKey, Owners>,
    ) {
        let (obj, name) = (store.obj, &store.name);
        if types.get(&store.value) != Some(&Type::Any) {
            return;
        }
        if store.keyed && !matches!(types.get(&obj), Some(Type::Struct(_) | Type::ClassRef(_))) {
            return;
        }
        let owners: Vec<String> = match class_of(types, obj) {
            Some(c) => vec![declared_class(&c).to_string()],
            None if member_held(types.get(&obj), name) => {
                names.insert(name.clone(), None);
                return;
            }
            None if !self.names.contains(name) => return,
            None => self.owner_anns(ast, at, types, obj),
        };
        let owners: Vec<String> = (owners.into_iter())
            .filter(|o| self.holds(o, name))
            .collect();
        if !owners.is_empty() {
            let classes = (owners.iter()).all(|o| ast.class_parents.contains_key(o));
            let at = names
                .entry(name.clone())
                .or_insert_with(|| Some(HashSet::new()));
            match at {
                Some(cs) if classes => cs.extend(owners),
                _ => *at = None,
            }
        }
    }

    /// The types the receiver `obj` of a store in `at` is written with,
    /// aliases followed: every annotation of a binding's name, or the
    /// field's annotation of a member read off a receiver whose type is
    /// one written.
    fn owner_anns(
        &self,
        ast: &Ast,
        at: &Ast,
        types: &HashMap<ExprId, Type>,
        obj: ExprId,
    ) -> Vec<String> {
        let bindings = self.anns.get_or_init(|| binding_anns(ast));
        let anns: Vec<String> = match at.get_expr(obj) {
            Expr::Ident(n) => bindings.get(n).cloned().unwrap_or_default(),
            Expr::Member { .. } => {
                let binding = |n: &str| match bindings.get(n).map(Vec::as_slice) {
                    Some([a]) => Some(a.clone()),
                    _ => None,
                };
                let class = |e: ExprId| class_of(types, e);
                written_ann(at, obj, &binding, &class).into_iter().collect()
            }
            _ => Vec::new(),
        };
        (anns.iter()).map(|a| unalias(ast, a).to_string()).collect()
    }

    /// Whether the type `owner` spells declares `name` held.
    fn holds(&self, owner: &str, name: &PropKey) -> bool {
        self.held.contains(&(owner.to_string(), name.clone()))
            || inlobj_fields::members(owner)
                .is_some_and(|ms| (ms.iter()).any(|(k, a)| *name == *k && self.objects.held(a)))
    }
}

/// The annotations of the annotated `let`s and parameters of `ast`, by
/// name.
fn binding_anns(ast: &Ast) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| match s {
        Stmt::LetDecl {
            name,
            type_ann: Some(ann),
            ..
        } => {
            out.entry(name.clone()).or_default().push(ann.clone());
        }
        Stmt::FnDecl { params, .. } => {
            for p in params {
                if let Some(ann) = &p.type_ann {
                    out.entry(p.name.clone()).or_default().push(ann.clone());
                }
            }
        }
        _ => {}
    });
    out
}

/// The class a receiver's type names, without its type arguments or a
/// specialization's suffix.
fn declared_class(c: &str) -> &str {
    let c = c.split('<').next().unwrap_or(c);
    c.split("$$").next().unwrap_or(c)
}

/// Whether the receiver type `t` is an object type whose member `name`
/// is declared with an object or a function type.
fn member_held(t: Option<&Type>, name: &PropKey) -> bool {
    let t = match t {
        Some(Type::Nullable(t, _)) => &**t,
        Some(t) => t,
        None => return false,
    };
    let Type::Struct(fs) = t else {
        return false;
    };
    (fs.iter()).any(|(k, t)| {
        k == name
            && match t {
                Type::Nullable(t, _) => is_held(t),
                t => is_held(t),
            }
    })
}

impl FieldStores {
    /// Respell `any` every held field named in `fields`, of every class
    /// but those `kept` lists for the name, declared object type and
    /// object type literal.
    pub(super) fn retype(
        &self,
        r: &mut Ast,
        fields: &HashMap<PropKey, Owners>,
        kept: &HashMap<PropKey, HashSet<String>>,
    ) {
        for s in &mut r.stmts {
            let Stmt::TypeDecl {
                name, fields: fs, ..
            } = s
            else {
                continue;
            };
            for (k, ann) in fs {
                if fields.contains_key(k)
                    && self.objects.held(ann)
                    && !kept.get(k).is_some_and(|cs| cs.contains(name))
                {
                    *ann = kw::any();
                }
            }
        }
        let names: HashSet<PropKey> = fields.keys().cloned().collect();
        inlobj_fields::retype(r, &self.objects, &names);
    }
}

/// The values of the object literal members named in `names` that
/// `types` types an object or a function. The literal's slot is the
/// compiler's inference from its first value, and the object is handed
/// as it is to a slot of a type its shape fits (`st(o, raw)` with
/// `st(x: { c: C }, v: any)`), so a reader through the literal's own
/// binding reads the slot the store wrote: it holds the value of any
/// kind, as the declared fields of the name do.
pub(super) fn lit_values(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    names: &HashSet<PropKey>,
) -> HashSet<ExprId> {
    let mut out = HashSet::new();
    if names.is_empty() {
        return out;
    }
    for e in &ast.exprs {
        let Expr::ObjectLit { fields } = e else {
            continue;
        };
        let held = |v: &ExprId| match types.get(v) {
            Some(Type::Nullable(t, _)) => is_held(t),
            Some(t) => is_held(t),
            None => false,
        };
        out.extend(
            (fields.iter())
                .filter(|(k, v)| names.contains(k) && held(v))
                .map(|(_, v)| *v),
        );
    }
    out
}

fn is_held(t: &Type) -> bool {
    matches!(t, Type::Struct(_) | Type::ClassRef(_) | Type::Function(..))
}
