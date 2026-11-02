//! The members of an object literal walked in source order: each
//! plain member lowered, each spread unfolded. Moved out of [`super`]
//! whole.

use super::{declared, order, regular_field::lower_regular_field};
use crate::ast::{ExprId, PropKey};
use crate::check_type_of_object_lit::same_property::replaces;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;

/// field types, values, the indices that are undefined, the spread
/// sources, the spread fields each source may lack, and the values a
/// later spelling of their property displaced
pub(super) type FieldEntries = (
    Vec<(PropKey, Type)>,
    Vec<Operand>,
    Vec<usize>,
    Vec<order::SpreadSrc>,
    Vec<(PropKey, Operand)>,
    Vec<(Operand, Type)>,
);

pub(super) fn lower_field_entries(
    ctx: &mut LowerCtx<'_>,
    entries: &[(PropKey, ExprId)],
    declared: Option<&declared::DeclaredObj>,
) -> FieldEntries {
    // Chunk 785 — the outer declared layout also pins NESTED object
    // literals: a field whose declared type is a struct passes its
    // StructId down through the same take-once hint channel, so
    // `const h: Holder = { sub: { v: 1 } }` lowers the inner literal
    // against Inner's slot reprs instead of first-matching a
    // same-shaped layout registered under an unrelated TypeDecl
    // (recursion covers arbitrary depth — each objlit re-enters
    // `lower` and forwards its own declared layout).
    let declared_fields: Option<Vec<(PropKey, Type)>> =
        declared.map(|d| ctx.struct_layouts[d.sid.0 as usize].clone());
    let owner_ann = declared.and_then(|d| d.ann.as_deref());
    let mut field_tys: Vec<(PropKey, Type)> = Vec::new();
    let mut field_vals: Vec<Operand> = Vec::new();
    // Rotation 549 — an owned field value (call product, nested
    // literal) is alive across every later field's lower; park it so
    // a throw there drops it (`{ a: mk(i), b: boom() }` on the struct
    // lane stranded the value per caught throw, 40MB over 600k).
    let mut parked: Vec<usize> = Vec::new();
    let mut spreads: Vec<order::SpreadSrc> = Vec::new();
    let mut spread_absent: Vec<(PropKey, Operand)> = Vec::new();
    let mut displaced: Vec<(Operand, Type)> = Vec::new();
    for (entry, (n, eid)) in entries.iter().enumerate() {
        // RFC 20260725-objlit-computed-key 刀 1 — a computed key has
        // no static field name, so the struct lane cannot place it;
        // only the dynobj lane (degraded / any-annotated /
        // any-argv-promoted declarations) evaluates it. Loud reject —
        // silently minting the sentinel name would orphan the key's
        // side effects and the property.
        if ctx.ast.objlit_computed_keys.contains_key(eid) {
            panic!(
                "ssa-lower: computed property key outside the dynobj lane \
                 is not yet supported (field `{}`)",
                n.lossy()
            );
        }
        if let Some(omit) = crate::check_type_of_object_lit::spread_omit_set(n) {
            let omit: Vec<PropKey> = omit.iter().map(|s| PropKey::from(*s)).collect();
            let (op, sid) = crate::ssa_lower_object_lit_spread::unfold_spread(
                ctx,
                (*eid, &entries[..entry]),
                &omit,
                &mut field_tys,
                &mut field_vals,
                &mut spread_absent,
                &mut displaced,
            );
            spreads.push(order::SpreadSrc {
                entry,
                op,
                sid,
                omit,
            });
            continue;
        }
        spread_absent.retain(|(k, _)| k != n && !replaces(n, k));
        make_way((&mut field_tys, &mut field_vals), n, &mut displaced);
        let declared_field_ty = declared_fields
            .as_ref()
            .and_then(|fs| fs.iter().find(|(fname, _)| fname == n))
            .map(|(_, fty)| *fty);
        lower_regular_field(
            ctx,
            n,
            *eid,
            declared_field_ty,
            owner_ann,
            &mut field_tys,
            &mut field_vals,
            &mut parked,
        );
    }
    (
        field_tys,
        field_vals,
        parked,
        spreads,
        spread_absent,
        displaced,
    )
}

/// Clear the way for the member `name`: a member spelling its property
/// under another slot leaves (`same_property`), the first one's place
/// kept for `name`. The values that leave are the literal's own stakes,
/// handed back in `displaced` to release once no member can throw.
pub(crate) fn make_way(
    (field_tys, field_vals): (&mut Vec<(PropKey, Type)>, &mut Vec<Operand>),
    name: &PropKey,
    displaced: &mut Vec<(Operand, Type)>,
) {
    let at: Vec<usize> = (0..field_tys.len())
        .filter(|&i| replaces(name, &field_tys[i].0))
        .collect();
    for &i in at.iter().rev() {
        displaced.push((field_vals[i], field_tys[i].1));
    }
    for &i in at.iter().skip(1).rev() {
        field_tys.remove(i);
        field_vals.remove(i);
    }
    if let Some(&i) = at.first() {
        field_tys[i].0 = name.clone();
    }
}
