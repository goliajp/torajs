//! Two rules on what an export shows a program that links the unit.
//!
//! A class's type parameter in the face of an export
//! ([`Rule::TypeParamInFace`]) would take a type only the program picks,
//! and the unit's code, compiled once, serves every program: the
//! parameter may name the class's type and nothing it hands over.
//!
//! A unit hands the program its own objects, and a program that awaits
//! one reads it as a thenable when it has a `then`; whether no object
//! of the program has one is a whole-program fact the program decides
//! without the unit's source. So the source neither declares a member
//! named `then` nor spells the string ([`Rule::ThenInSource`]).

use torajs_core::ast::{ClassMethod, Expr, Param, Stmt};

use super::{Out, Rule};
use crate::surface::{Exported, Surface};

impl Out<'_> {
    /// Every member face of an exported generic class that names one of
    /// its type parameters.
    pub(super) fn face_types(&mut self) {
        let s = self.s;
        for e in &s.exports {
            if let Exported::Class(c) = e {
                self.class_face_types(c);
            }
        }
    }

    fn class_face_types(&mut self, c: &Stmt) {
        let Stmt::ClassDecl {
            name,
            type_params,
            fields,
            ctor,
            methods,
            ..
        } = c
        else {
            return;
        };
        if type_params.is_empty() {
            return;
        }
        let at = self.s.class_at(name);
        for (f, ann) in fields {
            if mentions(ann, type_params) && !self.private(name, f) {
                let face = format!("{name}.{}", f.lossy());
                self.push(Rule::TypeParamInFace, face, at);
            }
        }
        if let Some(ctor) = ctor {
            self.param_types(
                &format!("{name}.constructor"),
                &ctor.params,
                type_params,
                at,
            );
        }
        for m in methods {
            if !self.private(name, &m.name) {
                self.method_face_types(name, m, type_params, at);
            }
        }
    }

    fn method_face_types(
        &mut self,
        class: &str,
        m: &ClassMethod,
        type_params: &[String],
        at: Option<usize>,
    ) {
        let name = format!("{class}.{}", m.name.lossy());
        self.param_types(&name, &m.params, type_params, at);
        if (m.return_type.as_deref()).is_some_and(|t| mentions(t, type_params)) {
            self.push(Rule::TypeParamInFace, format!("{name}:return"), at);
        }
    }

    fn param_types(
        &mut self,
        owner: &str,
        params: &[Param],
        type_params: &[String],
        at: Option<usize>,
    ) {
        for p in params {
            if (p.type_ann.as_deref()).is_some_and(|t| mentions(t, type_params)) {
                self.push(Rule::TypeParamInFace, format!("{owner}({})", p.name), at);
            }
        }
    }

    /// Every class member named `then` the source declares, every
    /// object literal key `then`, and every string `"then"`.
    pub(super) fn then_free(&mut self) {
        let s = self.s;
        let mut found: Vec<(String, Option<usize>)> = Vec::new();
        for c in s.classes() {
            let Stmt::ClassDecl {
                name,
                fields,
                methods,
                static_methods,
                ..
            } = c
            else {
                continue;
            };
            let mut members = (fields.iter().map(|(f, _)| f))
                .chain(methods.iter().chain(static_methods).map(|m| &m.name));
            if members.any(|k| k.lossy() == "then") {
                found.push((format!("{name}.then"), s.class_at(name)));
            }
        }
        for e in &s.ast.exprs {
            let then = match e {
                Expr::ObjectLit { fields } => fields.iter().any(|(k, _)| k.lossy() == "then"),
                Expr::String(s) => s == "then",
                _ => false,
            };
            if then {
                found.push(("then".to_string(), None));
            }
        }
        for (name, at) in found {
            self.push(Rule::ThenInSource, name, at);
        }
    }
}

/// The exported generic classes none of whose faces names a type
/// parameter of its own, by name, sorted: a program reaches each
/// through the one instance the unit compiled, whatever type
/// arguments it writes. A class with a breach of
/// [`Rule::TypeParamInFace`] is left out, a known breach too.
pub fn single_instance(s: &Surface) -> Vec<String> {
    let mut out = Out { s, v: Vec::new() };
    out.face_types();
    let breached = |class: &str| {
        out.v.iter().any(|v| {
            v.rule == Rule::TypeParamInFace
                && v.name
                    .strip_prefix(class)
                    .is_some_and(|r| r.starts_with('.'))
        })
    };
    let mut names: Vec<String> = (s.exports.iter())
        .filter_map(|e| match e {
            Exported::Class(Stmt::ClassDecl {
                name, type_params, ..
            }) if !type_params.is_empty() && !breached(name) => Some(name.clone()),
            _ => None,
        })
        .collect();
    names.sort();
    names
}

/// Whether the type annotation `ann` names one of `params`.
fn mentions(ann: &str, params: &[String]) -> bool {
    ann.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .any(|w| params.iter().any(|p| p == w))
}
