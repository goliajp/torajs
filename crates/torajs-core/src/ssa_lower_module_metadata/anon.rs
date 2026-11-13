//! The anonymous half of the class layout table: one row per object
//! layout no class declares, as Pass 1.5 saw them.

use std::collections::HashMap;

use crate::ssa::{self, ClassLayoutMeta, FieldMetaSpec, Module, Type};
use crate::ssa_lower::OBJ_HEADER_SIZE;
use crate::ssa_lower_anon_stamp::AnonStampPoolCell;

/// W-J Phase A0 (RFC 20260614-w-j-struct-reflect §3) — the anonymous
/// half of [`super::populate_class_layouts`], split out for file-size. It
/// reads none of the named walk's locals: the parameters here are
/// the whole of what it needs.
pub(super) fn register_anonymous_struct_layouts(
    class_name_to_tag: &HashMap<String, u32>,
    aliases: &HashMap<String, Type>,
    module: &Module,
    (pool, struct_layouts_pass15_len): (&AnonStampPoolCell, usize),
) -> Vec<(u32, ClassLayoutMeta)> {
    // W-J Phase A0 (RFC 20260614-w-j-struct-reflect §3) — anonymous
    // ObjectLit struct also registers a ClassLayoutMeta entry so the
    // downstream reflection substrate (Phase B `gOPD` struct cell arm /
    // Phase C `Object.keys`/`values`/`entries` / Phase D `inspect.rs`
    // Tag::Obj walker) can look up field metadata by `class_tag@+8`.
    //
    // A0 keeps stamp paths unchanged — `class_tag@+8` continues to be
    // 0 for ObjectLit, so these new entries are dead from the cycle
    // collector's perspective; the stamp is wired in Phase A1. The
    // only observable here is `__torajs_n_class_layouts` count grows
    // by anonymous-only sid count, validating that the dyld
    // chain-fixup substrate scales with entry growth.
    let named_sids: std::collections::HashSet<ssa::StructId> = class_name_to_tag
        .keys()
        .filter_map(|cname| match aliases.get(cname) {
            Some(Type::Obj(sid)) => Some(*sid),
            _ => None,
        })
        .collect();
    // W-J Phase A1 fix (P1 rc bug 2026-07-23) — only walk struct_layouts
    // up to the Pass-1.5 snapshot boundary. Every sid appended past
    // this index is Pass-2 territory: pool-assigned fresh anons get
    // emitted by `append_fresh_class_layouts` (matching the pool's
    // `next_tag_start = n_named + snapshot.len() + 1` invariant), and
    // pool-agnostic Pass-2 sids (e.g. iter_next's IteratorResult with
    // hardcoded class_tag=0) are never looked up in class_layouts.
    // Emitting either shape here shifts populate's implicit tag =
    // index+1, causing pool-vs-populate mismatch — for the crash
    // trigger `const t = xs.values(); t.next(); const objs = [{id:1}]`,
    // populate would emit IteratorResult at {id:1}'s pool tag → cycle
    // walker reads {id:1}'s scalar `1` as a heap child → SIGSEGV.
    let pool = pool.borrow();
    let mut rows = Vec::new();
    let layouts = &module.struct_layouts;
    for (sid_idx, layout) in layouts.iter().enumerate().take(struct_layouts_pass15_len) {
        let sid = ssa::StructId(sid_idx as u32);
        if named_sids.contains(&sid) {
            continue;
        }
        let mut child_offsets: Vec<u32> = Vec::new();
        let mut field_metadata: Vec<FieldMetaSpec> = Vec::new();
        for (i, (fname, fty)) in layout.iter().enumerate() {
            let off = OBJ_HEADER_SIZE as u32 + (i as u32) * 8;
            if fty.is_refcounted() {
                child_offsets.push(off);
            }
            // W-J Phase A3 — same per-field metadata population as the
            // named-class branch above. Anonymous structs share the
            // reflection consumer surface (`{a:1}` as `gOPD` target,
            // `Object.keys({a:1})` etc.).
            field_metadata.push(FieldMetaSpec {
                name: fname.clone(),
                offset: off,
                type_tag: ssa::field_type_tag_of(*fty),
            });
        }
        let tag = pool.snapshot_tag(sid);
        rows.push((
            tag,
            ClassLayoutMeta {
                class_name: format!("__anon_struct_{sid_idx}"),
                shown: None,
                child_offsets,
                field_metadata,
                is_named: false,
                is_generic: false,
                methods: Vec::new(),
            },
        ));
    }
    rows
}

/// Lay `rows` out by tag after the rows already in the table: the
/// runtime indexes the table by `class_tag - 1`, so each tag up to
/// `end` that no row takes (one a unit owns that this program has no
/// layout for) holds an empty row.
pub(super) fn place(mut rows: Vec<(u32, ClassLayoutMeta)>, end: u32, module: &mut Module) {
    rows.sort_by_key(|(tag, _)| *tag);
    for (tag, row) in rows {
        debug_assert!(
            tag as usize > module.class_layouts.len(),
            "two rows of tag {tag}"
        );
        while module.class_layouts.len() + 1 < tag as usize {
            module.class_layouts.push(ClassLayoutMeta::reserved());
        }
        module.class_layouts.push(row);
    }
    while module.class_layouts.len() < end as usize {
        module.class_layouts.push(ClassLayoutMeta::reserved());
    }
}
