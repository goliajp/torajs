//! The arrays of a candidate the lowering moves into the `any` lane.
//!
//! The width analysis demotes every array of an alias class that
//! reaches an `any` face (`num_width::escape`, W-ESC) to `any[]`, at
//! each slot declared with it: a binding, a parameter, a return, a
//! class field. That alias class is joined over the whole program,
//! through roads the census walk never follows: a container instance
//! handed to an `any` parameter (an any-widened clone's, entered from
//! a twin whose receiver is `any`) carries every array its fields hold
//! out with it. An array of the class held in such a slot holds boxed
//! cells, which an element held in place cannot be, so the class stays
//! out when the width analysis says any slot declared as an array of
//! it escapes.

use crate::ast::{Ast, Param, PropKey, Stmt};
use crate::num_width::{SlotKey, WidthTable};

use super::super::live_field_census::walk::nested_stmts;

/// The first slot declared as an array of `class` whose container
/// escapes into the `any` lane, spelled for the verdict.
pub(super) fn escaped_slot(class: &str, ast: &Ast, widths: &WidthTable) -> Option<String> {
    let mut slots = Slots {
        class,
        ast,
        widths,
        found: None,
    };
    slots.stmts(&ast.stmts, None);
    slots.found
}

struct Slots<'a> {
    class: &'a str,
    ast: &'a Ast,
    widths: &'a WidthTable,
    found: Option<String>,
}

impl Slots<'_> {
    /// Whether `ann` spells an array of the class, as the census reads
    /// annotations (`Holder::ann_cat`).
    fn arr(&self, ann: Option<&str>) -> bool {
        let Some(ann) = ann.map(str::trim) else {
            return false;
        };
        ann.strip_suffix("[]") == Some(self.class)
            || ann.strip_prefix("Array<").and_then(|a| a.strip_suffix('>')) == Some(self.class)
    }

    fn ask(&mut self, ann: Option<&str>, key: SlotKey) {
        if self.found.is_none() && self.arr(ann) && self.widths.slot_escapes_any(&key) {
            self.found = Some(format!("{key:?} holds an array that escapes into `any`"));
        }
    }

    /// `stmts` of the function `f` (`None`: the module body, whose
    /// bindings the lowering keys as globals).
    fn stmts(&mut self, stmts: &[Stmt], f: Option<&str>) {
        for s in stmts {
            self.stmt(s, f);
        }
    }

    fn stmt(&mut self, s: &Stmt, f: Option<&str>) {
        match s {
            Stmt::FnDecl {
                name,
                params,
                body,
                return_type,
                ..
            } => {
                self.params(name, params);
                self.ask(return_type.as_deref(), SlotKey::Ret(name.clone()));
                self.stmts(body, Some(name));
            }
            Stmt::LetDecl { name, type_ann, .. } => {
                let key = match f {
                    Some(f) => SlotKey::Local(f.to_string(), name.clone()),
                    None => SlotKey::Global(name.clone()),
                };
                self.ask(type_ann.as_deref(), key);
            }
            Stmt::TypeDecl { name, fields, .. } if self.ast.class_parents.contains_key(name) => {
                for (field, ann) in fields {
                    self.field(name, field, ann);
                }
            }
            _ => {}
        }
        nested_stmts(s, &mut |st| self.stmt(st, f));
    }

    fn params(&mut self, f: &str, params: &[Param]) {
        for p in params {
            let key = SlotKey::Param(f.to_string(), p.name.clone());
            self.ask(p.type_ann.as_deref(), key);
        }
    }

    fn field(&mut self, class: &str, field: &PropKey, ann: &str) {
        let holder = Box::new(SlotKey::Class(class.to_string()));
        self.ask(Some(ann), SlotKey::Field(holder, field.clone()));
    }
}
