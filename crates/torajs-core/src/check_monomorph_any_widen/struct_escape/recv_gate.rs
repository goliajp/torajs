//! Whether an object literal's method can run with a receiver other
//! than its literal ([`super::objlit_recv`]).
//!
//! A method reached as `lit.m()` runs with `lit` as `this`
//! (§13.3.6.1 EvaluateCall), and `lit` is of the literal's layout. A
//! receiver of another layout reaches the body only along these paths:
//! - the method value is read without being called there (`lit.m`,
//!   `lit?.m`, `lit["m"]`) and later called through `call` / `apply` /
//!   `bind` / `Reflect.apply`, or stored onto another object;
//! - an object comes to inherit from the literal (`Object.create`,
//!   `Object.setPrototypeOf`, `Reflect.setPrototypeOf`, a `__proto__`
//!   key), and the call finds the method on the prototype with the
//!   inheriting object as receiver (§10.1.8.1 OrdinaryGet);
//! - the method value is copied onto another object (`{ ...lit }`,
//!   `Object.assign`, `Object.values` / `entries` /
//!   `getOwnPropertyDescriptor(s)`, any `Reflect` operation).
//!
//! The twin is a clone of the body with every slot `any`, compiled per
//! method, so a program with many literal methods pays for every one
//! (60 factories of five methods: `tr build` 2.4x the instructions,
//! the artifact 1.5x the bytes). A method none of these paths reaches
//! keeps its typed body alone. A computed read with a key known only
//! at run time (`lit[k]`) is not followed here.

use std::collections::HashSet;

use crate::ast::{Ast, Expr, ExprId};

/// The paths of the module doc, collected once over the arena.
pub(super) struct RecvGate {
    /// some construct makes an object inherit from, or copy the methods
    /// of, an arbitrary object
    any_method: bool,
    /// the member names read as a value somewhere
    read_as_value: HashSet<String>,
}

impl RecvGate {
    pub(super) fn new(ast: &Ast) -> Self {
        let callees: HashSet<ExprId> = ast
            .exprs
            .iter()
            .filter_map(|e| match e {
                Expr::Call { callee, .. } | Expr::OptCall { callee, .. } => Some(*callee),
                _ => None,
            })
            .collect();
        let mut any_method = false;
        let mut read_as_value = HashSet::new();
        for (i, e) in ast.exprs.iter().enumerate() {
            match e {
                Expr::Member { obj, name } | Expr::OptChain { obj, name } => {
                    any_method |= rebinds(ast, *obj, name);
                    if !callees.contains(&ExprId(i as u32)) && !read_as_value.contains(name) {
                        read_as_value.insert(name.clone());
                    }
                }
                Expr::Index { index, .. } => {
                    if let Expr::String(k) = ast.get_expr(*index) {
                        read_as_value.insert(k.to_string_lossy_owned());
                    }
                }
                Expr::ObjectLit { fields } => {
                    any_method |= fields
                        .iter()
                        .any(|(k, _)| k == "__spread__" || k == "__proto__");
                }
                _ => {}
            }
        }
        RecvGate {
            any_method,
            read_as_value,
        }
    }

    /// Can the method stored under `key` run with another receiver?
    pub(super) fn may_rebind(&self, key: &str) -> bool {
        self.any_method || self.read_as_value.contains(key)
    }
}

/// Is `obj.name` one of the operations that hand an object's methods
/// to another receiver?
fn rebinds(ast: &Ast, obj: ExprId, name: &str) -> bool {
    let Expr::Ident(o) = ast.get_expr(obj) else {
        return false;
    };
    match o.as_str() {
        "Reflect" => true,
        "Object" => matches!(
            name,
            "create"
                | "setPrototypeOf"
                | "assign"
                | "values"
                | "entries"
                | "getOwnPropertyDescriptor"
                | "getOwnPropertyDescriptors"
        ),
        _ => false,
    }
}
