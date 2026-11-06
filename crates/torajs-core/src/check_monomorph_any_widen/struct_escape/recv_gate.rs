//! Whether an object literal's method can run with a receiver other
//! than its literal ([`super::objlit_recv`]).
//!
//! A method reached as `lit.m()` runs with `lit` as `this`
//! (§13.3.6.1 EvaluateCall), and `lit` is of the literal's layout. A
//! receiver of another layout reaches the body only along these paths:
//! - the method value is read without being called there (`lit.m`,
//!   `lit?.m`, `lit["m"]`, `lit[0]`) and later called through `call` /
//!   `apply` / `bind` / `Reflect.apply`, or stored onto another object;
//! - the method value is read through a key known only at run time
//!   (`lit[k]`, the `dst[k] = src[k]` of a for-in mixin, a Symbol key):
//!   any such read off a value that may be the literal counts;
//! - an object comes to inherit from the literal (`Object.create`,
//!   `Object.setPrototypeOf`, `Reflect.setPrototypeOf`, a `__proto__`
//!   key or assignment, a constructor's `.prototype` assigned), and the
//!   call finds the method on the prototype with the inheriting object
//!   as receiver (§10.1.8.1 OrdinaryGet);
//! - the method value is copied onto another object (`{ ...lit }`, an
//!   object rest pattern `{ a, ...rest } = lit`, `Object.assign`,
//!   `Object.values` / `entries` / `getOwnPropertyDescriptor(s)`, any
//!   `Reflect` operation);
//! - a `Proxy` wraps the literal and runs the method with the proxy as
//!   receiver (§10.5.8 [[Get]]).
//!
//! A call off an `any` value (`const x: any = lit; x.m(1)`) runs the
//! literal's method with the literal as receiver, but hands it its
//! arguments as they are, a missing one `undefined` (§10.2.1.4), and
//! a `number`, `boolean`, string, array, struct or function slot
//! cannot hold every value: the gate keeps those keys apart
//! ([`RecvGate::called_off_any`]), and only a method declaring such a
//! slot takes the twin for them.
//!
//! `Object`, `Reflect` and `Proxy` count wherever they are reached: by
//! name, through `globalThis` or `global`, or through a binding holding
//! them (`const O = Object`), in which case any use counts. Of
//! `Object`'s own operations, only those that can neither copy a method
//! nor set a prototype leave the methods alone.
//!
//! The twin is a clone of the body with every slot `any`, compiled per
//! method, so a program with many literal methods pays for every one
//! (60 factories of five methods: `tr build` 2.4x the instructions,
//! the artifact 1.5x the bytes). A method none of these paths reaches
//! keeps its typed body alone.

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, Expr, ExprId, PropKey, literal_prop_key};
use crate::check::Type;

/// The paths of the module doc, collected once over the arena.
pub(super) struct RecvGate {
    /// some construct makes an object inherit from, or copy the methods
    /// of, an arbitrary object, or reads a member through a key known
    /// only at run time
    any_method: bool,
    /// the member keys read as a value somewhere
    read_as_value: HashSet<PropKey>,
    /// the member keys called off an `any` value
    called_off_any: HashSet<PropKey>,
}

impl RecvGate {
    pub(super) fn new(ast: &Ast, types: &HashMap<ExprId, Type>) -> Self {
        let mut callees: HashSet<ExprId> = HashSet::new();
        let mut objs: HashSet<ExprId> = HashSet::new();
        let mut targets: HashSet<ExprId> = HashSet::new();
        for e in &ast.exprs {
            match e {
                Expr::Call { callee, .. } | Expr::OptCall { callee, .. } => {
                    callees.insert(*callee);
                }
                Expr::Member { obj, .. } | Expr::OptChain { obj, .. } => {
                    objs.insert(*obj);
                }
                Expr::Assign { target, .. } => {
                    targets.insert(*target);
                }
                _ => {}
            }
        }
        let mut any_method = false;
        let mut read_as_value = HashSet::new();
        let mut called_off_any = HashSet::new();
        for (i, e) in ast.exprs.iter().enumerate() {
            let id = ExprId(i as u32);
            any_method |= match e {
                Expr::Member { obj, name } | Expr::OptChain { obj, name } => {
                    if !callees.contains(&id) {
                        read_as_value.insert(PropKey::from(name.as_str()));
                    } else if matches!(types.get(obj), Some(Type::Any)) {
                        called_off_any.insert(PropKey::from(name.as_str()));
                    }
                    rebinds(ast, types, *obj, name)
                        || (!objs.contains(&id) && global_of(ast, id).is_some())
                }
                Expr::Index { obj, index } | Expr::OptIndex { obj, index } => {
                    match literal_prop_key(ast, *index) {
                        Some(k) => {
                            let proto = k == "__proto__" || k == "prototype";
                            read_as_value.insert(k);
                            proto && targets.contains(&id)
                        }
                        None => may_hold_literal(types.get(obj)),
                    }
                }
                Expr::Assign { target, .. } => matches!(
                    ast.get_expr(*target),
                    Expr::Member { name, .. } if name == "prototype" || name == "__proto__"
                ),
                Expr::Ident(n) => (!objs.contains(&id) && is_global(n)) || n == "__torajs_obj_rest",
                Expr::New { class_name, .. } => class_name == "Proxy",
                Expr::ObjectLit { fields } => fields.iter().any(|(k, _)| {
                    k == "__spread__" || k.starts_with("__spread_omit__:") || k == "__proto__"
                }),
                _ => false,
            };
        }
        RecvGate {
            any_method,
            read_as_value,
            called_off_any,
        }
    }

    /// Can the method stored under `key` run with another receiver?
    pub(super) fn may_rebind(&self, key: &PropKey) -> bool {
        self.any_method || self.read_as_value.contains(key)
    }

    /// Is the method stored under `key` called off an `any` value,
    /// which hands it its arguments unchecked?
    pub(super) fn called_off_any(&self, key: &PropKey) -> bool {
        self.called_off_any.contains(key)
    }
}

/// The names whose operations hand an object's methods to another
/// receiver, or make one object inherit from another.
fn is_global(name: &str) -> bool {
    matches!(
        name,
        "Object" | "Reflect" | "Proxy" | "globalThis" | "global"
    )
}

/// Which of [`is_global`]'s namespaces expression `e` names: an
/// identifier, or a member of `globalThis` / `global`.
fn global_of(ast: &Ast, e: ExprId) -> Option<&str> {
    match ast.get_expr(e) {
        Expr::Ident(n) if is_global(n) => Some(n),
        Expr::Member { obj, name } | Expr::OptChain { obj, name }
            if is_global(name) && names_global_object(ast, *obj) =>
        {
            Some(name)
        }
        _ => None,
    }
}

/// Does `e` name the global object, as `globalThis` or `global`?
fn names_global_object(ast: &Ast, e: ExprId) -> bool {
    matches!(ast.get_expr(e), Expr::Ident(g) if g == "globalThis" || g == "global")
}

/// Is `obj.name` one of the operations that hand an object's methods
/// to another receiver? `obj` is a namespace by name or by its type
/// (a binding holding `Object`).
fn rebinds(ast: &Ast, types: &HashMap<ExprId, Type>, obj: ExprId, name: &str) -> bool {
    let ns = global_of(ast, obj).or(match types.get(&obj) {
        Some(Type::Object(n)) => Some(*n),
        _ => None,
    });
    match ns {
        Some("Reflect" | "Proxy") => true,
        Some("Object") => !matches!(
            name,
            "keys"
                | "freeze"
                | "isFrozen"
                | "seal"
                | "isSealed"
                | "preventExtensions"
                | "isExtensible"
                | "is"
                | "getOwnPropertyNames"
                | "getOwnPropertySymbols"
                | "getPrototypeOf"
                | "hasOwn"
                | "groupBy"
                | "fromEntries"
                | "prototype"
        ),
        // `globalThis.x` reads a global binding; `globalThis.Object`
        // itself is caught where it is used
        _ => false,
    }
}

/// Can a value of type `ty` be an object literal, so that a computed
/// read off it may read one of its methods? A container answers its
/// elements, never a method of a literal it holds.
fn may_hold_literal(ty: Option<&Type>) -> bool {
    match ty {
        Some(
            Type::Array(_)
            | Type::String
            | Type::Literal(_)
            | Type::Map(..)
            | Type::Set
            | Type::Number
            | Type::Boolean,
        ) => false,
        Some(Type::Object(n)) => matches!(*n, "Object" | "Reflect" | "Proxy"),
        Some(Type::Nullable(t, _)) => may_hold_literal(Some(t)),
        Some(Type::Union(ts)) => ts
            .iter()
            .any(|t| !matches!(t, Type::Null | Type::Undefined) && may_hold_literal(Some(t))),
        _ => true,
    }
}
