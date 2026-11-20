//! What the shadow census (`super::shadow_names`) leaves on the AST,
//! and the answers the lowering reads off it.

use std::collections::{HashMap, HashSet};

use super::super::{Ast, ExprId, PropKey};
use super::accessor_names::{AccessorFieldNames, Reach};

/// The shadow census's verdicts, settled after checking.
#[derive(PartialEq, Debug, Clone, Default)]
pub struct ShadowFacts {
    /// The fields a write of the program can park in the sidecar: a
    /// value the layout slot has no spelling for, written through the
    /// any lane (`super::shadow_names`). A typed read of one tests the
    /// same header bit as an accessor's and answers the sidecar.
    pub(super) shadow: Reach,
    /// The fields only a typed store through a class instance parks a
    /// value in, each with the classes a typed read through a value of
    /// whose type can meet such a store (`super::shadow_names::classed`).
    pub(super) shadow_by_class: HashMap<String, HashSet<String>>,
    /// The fields a `number` the program writes through the any lane
    /// can reach: it fits an f64 slot, and shadows any other.
    pub(super) shadow_number: Reach,
    /// A cast from the any lane into a layout with an optional member
    /// can build a cell lacking it (`super::cast_targets`), so the
    /// absent set is in play even when no literal leaves a member out.
    pub cast_leaves_members_out: bool,
    /// The optional `number` members whose slot is an f64
    /// (`super::optional_number_fields`): a literal
    /// stores a value such a slot cannot spell through the any lane.
    pub(super) optional_number: HashSet<PropKey>,
    /// The members whose typed reads the checker typed `any`: an
    /// any-lane write can leave them holding a value of another type
    /// (`check_type_of_member::mistyped_read`).
    pub(super) mistyped: super::shadow_names::ShadowedNames,
    /// What the census over this program found, by the kind of the
    /// written value. Over the mono program it sees the specializations
    /// the checker's runs over the generic program did not; a read that
    /// would answer otherwise under it asks for another round
    /// (`check_entry::check_round`).
    pub(crate) found: super::shadow_names::ShadowedNames,
    /// Each store the census counted, with the expression it writes
    /// through; listed only when the checker's reads asked about a
    /// stored name (`super::shadow_names::store_sites`).
    pub(crate) store_sites: Vec<super::shadow_names::StoreSite>,
    /// The heap member reads the checker typed `any` for a stored value:
    /// (read, receiver, member).
    pub(crate) heap_reads: Vec<(ExprId, ExprId, String)>,
}

impl Reach {
    pub(super) fn may(&self, name: &str) -> bool {
        match self {
            Reach::None => false,
            Reach::Names(n) => n.contains(name),
            Reach::All => true,
        }
    }
}

impl AccessorFieldNames {
    /// Whether `name` is an optional `number` member kept in an f64 slot.
    pub fn optional_number_member(&self, name: &PropKey) -> bool {
        self.shadowed.optional_number.contains(name)
    }

    /// Every optional `number` member kept in an f64 slot.
    pub fn optional_number_members(&self) -> &HashSet<PropKey> {
        &self.shadowed.optional_number
    }

    /// Whether the checker typed the reads of the member `name`, whose
    /// slot is a `slot` one, `any` for a value of another type an
    /// any-lane write can leave there.
    pub fn mistyped_read(&self, name: &str, slot: super::shadow_names::SlotKind) -> bool {
        self.shadowed.mistyped.may_mistype(name, slot)
    }

    /// Whether the checker typed the read of the heap member `name` of a
    /// receiver typed `recv` `any` (`ShadowedNames::heap_member_mistypes`).
    pub fn heap_member_mistyped(&self, recv: &crate::check::Type, name: &str) -> bool {
        self.shadowed.mistyped.heap_member_mistypes(recv, name)
    }

    /// Whether a write of the program can leave the declared field
    /// `name` holding a value its slot cannot spell; `f64_slot` says
    /// the slot holds every number, which a `number` write then fits.
    pub fn may_shadow(&self, name: &str, f64_slot: bool) -> bool {
        self.may_shadow_in(name, f64_slot, || None)
    }

    /// [`AccessorFieldNames::may_shadow`] for the field of a receiver
    /// whose class type `class` answers (`shadow_names::classed::key`),
    /// `None` for any other receiver: a store keyed by another class
    /// reaches it only when the two class types can hold an instance of
    /// one class. `class` runs only for a name such a store writes.
    pub fn may_shadow_in<'c>(
        &self,
        name: &str,
        f64_slot: bool,
        class: impl FnOnce() -> Option<&'c str>,
    ) -> bool {
        let s = &self.shadowed;
        s.shadow.may(name)
            || (!f64_slot && s.shadow_number.may(name))
            || (s.shadow_by_class.get(name))
                .is_some_and(|readers| class().is_none_or(|c| readers.contains(c)))
    }

    /// Whether a write of the program can give an instance an own
    /// property `name` that no layout slot holds, shadowing a method of
    /// its class: a write through the any lane of a value of any kind,
    /// or a definer.
    pub fn may_own(&self, name: &str) -> bool {
        self.may_shadow(name, false) || self.may(name)
    }

    /// Whether [`AccessorFieldNames::may_own`] answers yes for some name.
    pub fn may_own_any(&self) -> bool {
        let none = |r: &Reach| matches!(r, Reach::None);
        self.reaches_any()
            || !none(&self.shadowed.shadow)
            || !none(&self.shadowed.shadow_number)
            || !self.shadowed.shadow_by_class.is_empty()
    }

    /// [`AccessorFieldNames::may`] as it will answer once
    /// [`AccessorFieldNames::settle_key_reads`] has run over
    /// `expr_types`, for a pass that runs before.
    pub(super) fn may_settled(
        &self,
        ast: &Ast,
        expr_types: &HashMap<ExprId, crate::check::Type>,
    ) -> impl Fn(&str) -> bool + use<'_> {
        let open = self.key_reads_open(ast, expr_types);
        move |name: &str| open || self.reach.may(name)
    }
}
