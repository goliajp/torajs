//! `__struct(...)` marker decoder of [`super::parse_type`]; recursion
//! goes back through `super::parse_type`.

use crate::ast::{GenericStructDecls, PropKey};
use std::collections::HashMap;

use crate::ssa::{self, Type};

use super::parse_struct_field_type;

/// `__struct(name:T|...)` — parse each field ann (field position:
/// a nullish `number|boolean` → Any, RFC 20260710 C4), dedup
/// against the existing struct_layouts pool, intern. `inner` is the
/// annotation between `__struct(` and the trailing `)`.
pub(super) fn parse_struct(
    inner: &str,
    aliases: &HashMap<String, Type>,
    arr_layouts: &mut crate::ssa::ArrLayouts,
    fn_sigs: &mut crate::ssa::FnSigs,
    generic_struct_decls: &GenericStructDecls,
    struct_layouts: &mut Vec<Vec<(PropKey, Type)>>,
    inst_memo: &mut crate::ssa_lower_parse_type::InstMemo,
) -> Type {
    let mut fields: Vec<(PropKey, Type)> = Vec::new();
    // One splitter for this encoding, shared with the checker
    // (`ast::type_ann::scan::split_top_pipe`). The hand-rolled copies this
    // family used to keep drifted apart twice: chunk 794 taught one of
    // them that the `>` of a return arrow is not a generic closer, and
    // r381 found two more still nesting parens only.
    for part in crate::ast::type_ann::scan::split_top_pipe(inner) {
        let (n, t) = part.split_once(':').unwrap_or((part, ""));
        // `a?` is the plain optional member; `a??` spells `null` /
        // `undefined` in its own type (`parser::type_ann::inline_obj`)
        let plain_optional = n.ends_with('?') && !n.ends_with("??");
        let fty = parse_struct_field_type(
            t,
            plain_optional,
            aliases,
            arr_layouts,
            fn_sigs,
            generic_struct_decls,
            struct_layouts,
            inst_memo,
        );
        let name = crate::ast::type_ann::literal::read_member(n.trim_end_matches('?'))
            .unwrap_or_else(|| panic!("ssa-lower: malformed member name `{n}`"));
        fields.push((name, fty));
    }
    // Intern by structural equality.
    for (i, ex) in struct_layouts.iter().enumerate() {
        if *ex == fields {
            return Type::Obj(ssa::StructId(i as u32));
        }
    }
    let id = ssa::StructId(struct_layouts.len() as u32);
    struct_layouts.push(fields);
    Type::Obj(id)
}
