//! The kind of a member's slot, which says what written values it fits.

use crate::ast::type_ann::literal::Lit;
use crate::check::Type;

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
    /// An object, array or closure slot of an object literal's member
    /// (`SlotKind::objlit_heap_member`): it keeps the cell it was built
    /// with, and every value a store writes waits in the sidecar. Only a
    /// store that names the member can leave a value there; a name a
    /// structural crossing reads by name alone holds no stored value.
    Heap,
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

    /// Whether the member `name` of a receiver typed `recv` is an
    /// object, array or function member of an object literal's type,
    /// whose slot is a [`SlotKind::Heap`] one. A class instance's member
    /// keeps its read, and so does a member typed by a class, whose type
    /// the declared field still names unresolved.
    pub fn objlit_heap_member(recv: &Type, name: &str) -> bool {
        let mut recv = recv;
        while let Type::Nullable(inner, _) = recv {
            recv = inner;
        }
        let Type::Struct(fields) = recv else {
            return false;
        };
        fields.iter().any(|(k, t)| {
            k == name && matches!(t, Type::Struct(_) | Type::Array(_) | Type::Function(..))
        })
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
