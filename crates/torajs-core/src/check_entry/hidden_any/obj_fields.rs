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
use crate::ast::{Ast, Expr, ExprId, PropKey, Stmt};
use crate::ast_throw_info::{class_of, unalias, written_ann};
use crate::check::Type;

/// A field: its class and its name.
type Field = (String, PropKey);

/// The classes whose receivers a field name is stored an `any` value
/// through, or `None` when one of the receivers is of another type.
pub(super) type Owners = Option<HashSet<String>>;

/// The fields of a program's classes and declared object types declared
/// with an object type (`super::retypable::object_ann`) or a function
/// type, and every `o.f = v` or `o["f"] = v` of the program that names
/// one of them: what every check round asks again with its own types. Bindings
/// resolve by name, and every annotation a name is written with counts,
/// so a same-named binding elsewhere can widen a field too, which costs
/// the typed lane, never an answer. The specializations the mono pass
/// clones are not read: a class factory's all-`any` twin is minted
/// ahead of any call that needs it, and a store of one of its
/// parameters would widen the field for every instance.
pub(super) struct FieldStores {
    objects: ObjectTypes,
    held: HashSet<Field>,
    /// each store naming one of the held fields
    stores: Vec<Store>,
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
        // a member of an object type literal is a field of a type with no name
        let lits = inlobj_held_names(ast, &objects);
        let mut names: HashSet<&PropKey> = held.iter().map(|(_, k)| k).collect();
        names.extend(&lits);
        let mut stores = Vec::new();
        // a program declaring no held field has no store to name one
        let exprs = if names.is_empty() {
            &[][..]
        } else {
            &ast.exprs[..]
        };
        for e in exprs {
            let Expr::Assign { target, value } = e else {
                continue;
            };
            let (obj, name, keyed) = match ast.get_expr(*target) {
                Expr::Member { obj, name } => (*obj, PropKey::from(name), false),
                Expr::Index { obj, index } => match crate::ast::literal_prop_key(ast, *index) {
                    Some(key) if key.as_str().is_some() => (*obj, key, true),
                    _ => continue,
                },
                _ => continue,
            };
            if names.contains(&name) {
                stores.push(Store {
                    obj,
                    value: *value,
                    name,
                    keyed,
                });
            }
        }
        FieldStores {
            objects,
            held,
            stores,
            anns: OnceCell::new(),
        }
    }

    /// The names of the held fields some store hands a value `types`
    /// types `any`, `o` an instance of the class or a binding annotated
    /// with the type. A field widened is widened under its name in every
    /// held type and object type literal ([`retype`]): a
    /// subclass shares its parent's slots, and an object of one type
    /// is handed as it is to a slot of another type its shape fits (a
    /// class instance to a parameter of a declared object type, an
    /// interface to its parent's), so a reader through any of them
    /// reads the slot the store wrote.
    pub(super) fn found(
        &self,
        ast: &Ast,
        types: &HashMap<ExprId, Type>,
    ) -> HashMap<PropKey, Owners> {
        let mut names: HashMap<PropKey, Owners> = HashMap::new();
        for store in &self.stores {
            let (obj, name) = (store.obj, &store.name);
            if types.get(&store.value) != Some(&Type::Any) {
                continue;
            }
            if store.keyed && !matches!(types.get(&obj), Some(Type::Struct(_) | Type::ClassRef(_)))
            {
                continue;
            }
            let owners: Vec<String> = match class_of(types, obj) {
                Some(c) => vec![c],
                None => self.owner_anns(ast, types, obj),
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
        names
    }

    /// The types the receiver `obj` is written with, aliases followed:
    /// every annotation of a binding's name, or the field's annotation
    /// of a member read off a receiver whose type is one written.
    fn owner_anns(&self, ast: &Ast, types: &HashMap<ExprId, Type>, obj: ExprId) -> Vec<String> {
        let bindings = self.anns.get_or_init(|| binding_anns(ast));
        let anns: Vec<String> = match ast.get_expr(obj) {
            Expr::Ident(n) => bindings.get(n).cloned().unwrap_or_default(),
            Expr::Member { .. } => {
                let binding = |n: &str| match bindings.get(n).map(Vec::as_slice) {
                    Some([a]) => Some(a.clone()),
                    _ => None,
                };
                let class = |e: ExprId| class_of(types, e);
                written_ann(ast, obj, &binding, &class)
                    .into_iter()
                    .collect()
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

/// The names of the held members of the object type literals the
/// program's bindings are annotated with.
fn inlobj_held_names(ast: &Ast, objects: &ObjectTypes) -> HashSet<PropKey> {
    let mut out = HashSet::new();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| match s {
        Stmt::LetDecl {
            type_ann: Some(a), ..
        } => inlobj_fields::held_names(objects, a, &mut out),
        Stmt::FnDecl { params, .. } => {
            for a in params.iter().filter_map(|p| p.type_ann.as_deref()) {
                inlobj_fields::held_names(objects, a, &mut out);
            }
        }
        _ => {}
    });
    out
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
                    *ann = "any".to_string();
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
