//! The member names a program's writes can shadow, by the kind of the
//! written value.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use super::classed;
use super::names::Names;
use super::{ClassShapes, ProgramWrites, SlotKind, writes};
use crate::ast::{Ast, ExprId};
use crate::check::Type;

/// The member names the program's writes can leave holding a value
/// their slot has no spelling for, each set by the kind of the value
/// (`ShadowedNames`). A write that may reach every name (a computed key
/// on an `any` receiver) is no name of its own and is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShadowedNames {
    /// Written a value of any kind.
    pub unknown: HashSet<String>,
    /// Written a number.
    pub number: HashSet<String>,
    /// Written a string.
    pub string: HashSet<String>,
    /// Written a boolean.
    pub boolean: HashSet<String>,
    /// Removed by a delete (`delete`, `Reflect.deleteProperty`), which
    /// is the one write that changes what an accessor member answers.
    pub deleted: HashSet<String>,
    /// Whether some delete may remove any name (a computed key).
    pub deleted_all: bool,
    /// Written a value of any kind by a typed store into an instance of
    /// a class, by the class (`classed`).
    pub classed: classed::Classed,
    /// What may stand behind a class type, as the checker noted it.
    pub(crate) admitted: classed::Admitted,
    /// Named by a store of a value of any kind: the names above before
    /// the structural crossings' names join `unknown`
    /// (`Names::take_any_fields`). Only these can find a value waiting
    /// in a [`SlotKind::Heap`] slot's sidecar.
    pub stored: HashSet<String>,
}

impl ShadowedNames {
    pub fn of(ast: &Ast, expr_types: &HashMap<ExprId, Type>) -> Self {
        let (structs, aliases, generic_aliases) = Default::default();
        let classes = ClassShapes {
            structs: &structs,
            aliases: &aliases,
            generic_aliases: &generic_aliases,
        };
        ShadowedNames::of_shared(ast, expr_types, &ProgramWrites::default(), classes)
    }

    /// [`ShadowedNames::of`] under one of the runs of a fixpoint over
    /// `ast`, which share what `program` reads off the program alone.
    pub(crate) fn of_shared<'a>(
        ast: &'a Ast,
        expr_types: &HashMap<ExprId, Type>,
        program: &ProgramWrites<'a>,
        classes: ClassShapes<'_>,
    ) -> Self {
        let settled = OnceCell::new();
        let accessor = |n: &str| {
            (settled.get_or_init(|| ast.accessor_field_names.may_settled(ast, expr_types)))(n)
        };
        let mut names = writes(
            ast,
            expr_types,
            &HashSet::new(),
            &accessor,
            program,
            classes,
        );
        let stored = names.stored();
        names.take_any_fields(classes.structs);
        ShadowedNames::of_names(&names, &stored)
    }

    /// The user-named members a pass reached, by the kind of the value;
    /// `stored` holds the names its stores reached (`Names::stored`).
    pub(super) fn of_names(names: &Names, stored: &HashSet<String>) -> Self {
        let (classed, admitted) = classed::of(&names.classed);
        ShadowedNames {
            unknown: user(&names.any),
            number: user(&names.number),
            string: user(&names.string),
            boolean: user(&names.boolean),
            deleted: user(&names.deleted),
            deleted_all: names.all_deleted,
            classed,
            admitted,
            stored: user(stored),
        }
    }

    pub fn is_subset(&self, other: &ShadowedNames) -> bool {
        self.unknown.is_subset(&other.unknown)
            && self.number.is_subset(&other.number)
            && self.string.is_subset(&other.string)
            && self.boolean.is_subset(&other.boolean)
            && self.deleted.is_subset(&other.deleted)
            && (!self.deleted_all || other.deleted_all)
            && self.classed.is_subset(&other.classed)
            && self.admitted.is_subset(&other.admitted)
            && self.stored.is_subset(&other.stored)
    }

    pub fn extend(&mut self, other: ShadowedNames) {
        self.unknown.extend(other.unknown);
        self.number.extend(other.number);
        self.string.extend(other.string);
        self.boolean.extend(other.boolean);
        self.deleted.extend(other.deleted);
        self.deleted_all |= other.deleted_all;
        self.classed.extend(other.classed);
        self.admitted.extend(other.admitted);
        self.stored.extend(other.stored);
    }

    /// Whether the member `name`, whose slot is a `slot` one, may hold a
    /// value of another type. A member the compiler mints (`__state`,
    /// `__sent`, an awaited value's slot) is read by the code it
    /// generates, which casts what the protocol hands it; its reads keep
    /// their type and their guard.
    pub fn may_mistype(&self, name: &str, slot: SlotKind) -> bool {
        self.mistypes(name, slot, &|_| true)
    }

    /// Whether the read of the member `name` of a receiver typed `recv`
    /// answers a value a store left in a [`SlotKind::Heap`] slot's
    /// sidecar, so the read is `any`. The checker and the lowering both
    /// ask this, of the same receiver expression's type.
    pub fn heap_member_mistypes(&self, recv: &Type, name: &str) -> bool {
        SlotKind::objlit_heap_member(recv, name) && self.may_mistype(name, SlotKind::Heap)
    }

    /// [`ShadowedNames::may_mistype`], counting the stores keyed by a
    /// class `meets` picks.
    pub(super) fn mistypes(
        &self,
        name: &str,
        slot: SlotKind,
        meets: &dyn Fn(&str) -> bool,
    ) -> bool {
        if slot == SlotKind::Accessor {
            return !name.starts_with("__") && (self.deleted_all || self.deleted.contains(name));
        }
        if slot == SlotKind::Heap {
            return !name.starts_with("__") && self.stored.contains(name);
        }
        let other = |kind, names: &HashSet<String>| slot != kind && names.contains(name);
        !name.starts_with("__")
            && (self.unknown.contains(name)
                || other(SlotKind::Number, &self.number)
                || other(SlotKind::String, &self.string)
                || other(SlotKind::Boolean, &self.boolean)
                || self.classed.of_name(name).any(meets))
    }
}

/// The names of `ns` the program spells: a member the compiler mints
/// never mistypes (`ShadowedNames::may_mistype`).
fn user(ns: &HashSet<String>) -> HashSet<String> {
    (ns.iter().filter(|n| !n.starts_with("__")))
        .cloned()
        .collect()
}
