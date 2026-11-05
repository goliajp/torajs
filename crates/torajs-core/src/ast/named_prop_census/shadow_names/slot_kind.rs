//! The kind of a member's slot, which says what written values it fits.

use crate::check::{Lit, Type};

/// What a member's slot holds as it is: a value of that kind written
/// through the any lane lands in the slot (`struct_data_field_set`), a
/// value of any other kind in the sidecar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotKind {
    Number,
    String,
    Boolean,
    /// A slot no write is known to fit.
    Other,
    /// No slot: an accessor member, whose getter answers the read
    /// whatever a [[Set]] wrote. Only a delete can leave its read
    /// answering something else.
    Accessor,
}

impl SlotKind {
    /// The slot of a member of the checked type `t`: a `number`,
    /// `string` or `boolean` member, or one of a literal type (`k: 1`),
    /// whose slot is its base type's. The lowering reads the same answer
    /// off the slot's type ([`SlotKind::of_slot`]); the two have to
    /// agree, or the checker retypes a read the lowering keeps bare.
    pub fn of_member(t: &Type) -> SlotKind {
        match t {
            Type::Number | Type::Literal(Lit::Num(_)) => SlotKind::Number,
            Type::String | Type::Literal(Lit::Str(_)) => SlotKind::String,
            Type::Boolean | Type::Literal(Lit::Bool(_)) => SlotKind::Boolean,
            _ => SlotKind::Other,
        }
    }

    /// The kind of a layout slot of the lowering's type `t`.
    pub fn of_slot(t: crate::ssa::Type) -> SlotKind {
        use crate::ssa::Type as S;
        match t {
            S::F64 | S::I64 | S::I32 => SlotKind::Number,
            S::Str | S::Substr => SlotKind::String,
            S::Bool => SlotKind::Boolean,
            _ => SlotKind::Other,
        }
    }
}
