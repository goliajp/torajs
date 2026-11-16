//! Which instances a class slot's cast takes as they are.

use super::{HELD, OPEN, OPEN_DYN, PlanTables};
use crate::ssa::Type;
use crate::ssa_lower_instanceof::tags::descendant_tags;

/// The tags of the instances a slot of the class `c` takes: its own
/// and its descendants', and those of every class admitted into the
/// class type (`Ast::class_crossings`) that lays the class's fields out
/// in another order, which the slot's readers read by name; and the
/// node's flags for them: `HELD` when there is such a class, `OPEN`
/// when an object of no known layout may stand behind the class, so
/// that the struct cell of an object of no class keeps its identity in
/// the slot when each heap field holds a cell of its type (a heap field
/// then reads the cell the object holds), and
/// `OPEN_DYN` besides when every field of the class is of a kind a
/// by-name read judges by the value alone, so that a dynamic object
/// does too (its arrays are any-lane blocks, and it is copied instead,
/// its fields cast). An admitted class whose layout the class's fields
/// lead is not listed: a cell of it fits the layout field for field,
/// and an instance of another class reached through `any` is no
/// instance of the slot's class.
pub(super) fn class_tags(t: &PlanTables<'_>, c: &str) -> (Vec<u32>, u8) {
    let ast = t.ast;
    let mut tags = descendant_tags(&ast.class_parents, t.class_name_to_tag, c);
    if ast.class_crossings.is_empty() {
        return (tags, 0);
    }
    let layout = |n: &str| match t.aliases.get(n) {
        Some(Type::Obj(sid)) => Some(&t.struct_layouts[sid.0 as usize]),
        _ => None,
    };
    let Some(own) = layout(c) else {
        return (tags, 0);
    };
    let leads = |l: &Vec<(crate::ast::PropKey, Type)>| {
        l.len() >= own.len() && own.iter().zip(l).all(|((a, _), (b, _))| a == b)
    };
    let held =
        crate::check_assignable::class_crossing::held(&ast.class_parents, &ast.class_crossings, c);
    let n = tags.len();
    let reordered = held.iter().filter(|h| layout(h).is_some_and(|l| !leads(l)));
    tags.extend(reordered.filter_map(|h| t.class_name_to_tag.get(h)));
    tags.sort();
    tags.dedup();
    let unknown = |h: &String| {
        crate::check_assignable::class_crossing::behind_object(h)
            .is_some_and(|(iface, laid)| !laid || ast.iface_slots.witnesses.contains_key(iface))
    };
    let held_flag = if tags.len() > n { HELD } else { 0 };
    let open_flag = match held.iter().any(unknown) {
        false => 0,
        true if own.iter().all(|(_, t)| read_tests(*t)) => OPEN | OPEN_DYN,
        true => OPEN,
    };
    (tags, held_flag | open_flag)
}

/// The flags of an object type's node laid out as `layout` when every
/// receiver of it reads each field by name (`Ast::struct_crossings`):
/// it takes the struct cell of another object as it is, as an open
/// class slot does, and a dynamic object too when every field is
/// judged by the value. An object field is: such a receiver reads it
/// by name and casts what it answers into the field's layout
/// (`exotic_read::convert`'s `Conv::Shape`), so a nested object keeps
/// its identity at every depth.
pub(super) fn struct_open(t: &PlanTables<'_>, layout: &[(crate::ast::PropKey, Type)]) -> u8 {
    let crossings = &t.ast.struct_crossings;
    let judged = |t: Type| read_tests(t) || matches!(t, Type::Obj(_));
    match crate::ssa_lower::proofs::crossed::shapes::whole_layout(crossings, layout) {
        false => 0,
        true if layout.iter().all(|(_, t)| judged(*t)) => OPEN | OPEN_DYN,
        true => OPEN,
    }
}

/// Whether a by-name read of a field of type `t` judges the value it
/// answers by the value alone.
fn read_tests(t: Type) -> bool {
    matches!(
        t,
        Type::F64
            | Type::I64
            | Type::I32
            | Type::Bool
            | Type::Str
            | Type::Any
            | Type::BigInt
            | Type::Date
            | Type::Symbol
    )
}
