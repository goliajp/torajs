//! Module-metadata globals builders drained from the tail of
//! `lower_inner` (chunk-331 of the lower_inner RFC decomp, after Pass
//! 0.5 / Pass 1 / Intrinsics-table siblings in chunks 328-330):
//!
//! * `populate_class_layouts` — T-26.C named classes + W-J Phase A0
//!   anonymous structs. Both produce `ClassLayoutMeta` rows with
//!   per-field offsets, refcounted-children list, and per-field type
//!   tags driving the runtime's gOPD / Object.keys / inspect.rs /
//!   cycle-collector substrates. W-J Phase A1's `append_fresh_*` for
//!   Pass-2-fresh sids still lives in `ssa_lower_anon_stamp` —
//!   `lower_inner` calls it directly after this sibling returns.

use std::collections::HashMap;

use crate::ssa::{self, ClassLayoutMeta, FieldMetaSpec, Module, Type};
use crate::ssa_lower::OBJ_HEADER_SIZE;
use crate::ssa_lower_module_metadata_methods::OwnMethods;

mod anon;
mod this_free;
use anon::register_anonymous_struct_layouts;
use this_free::collect_this_free_fids;

/// A generic class's identity per base name: method table and `shown`.
pub(crate) type GenericIdentities = HashMap<String, (Vec<ssa::MethodMetaSpec>, Option<(u32, u32)>)>;

/// Returns each GENERIC class's re-targeted method table and `shown`
/// range (base name → identity) so `append_fresh_class_layouts` can
/// dress the per-factory rows the pool recorded (405-03).
pub(crate) fn populate_class_layouts(
    ast: &crate::ast::Ast,
    fn_table: &crate::ssa::FnTable,
    boxed_entries: &HashMap<ssa::FuncId, (ssa::FuncId, ssa::SigId)>,
    class_name_to_tag: &HashMap<String, u32>,
    aliases: &HashMap<String, Type>,
    module: &mut Module,
    snapshot: (&crate::ssa_lower_anon_stamp::AnonStampPoolCell, usize),
) -> GenericIdentities {
    // T-26.C — named-class metadata, walked in `class_name_to_tag`
    // order so the resulting Vec lines up with the runtime's index
    // arithmetic (cycle collector indexes class_layouts via
    // `class_tag - 1`). Class instances live behind a 24-byte object
    // header so field i is at `OBJ_HEADER_SIZE + i*8`. Non-class types
    // (anonymous `type X = {...}` aliases) get tag 0 and are
    // excluded — cycle detection on them needs heap-header-keyed sid
    // lookup as a follow-up.
    let mut class_names_by_tag: Vec<(&String, u32)> =
        class_name_to_tag.iter().map(|(n, t)| (n, *t)).collect();
    class_names_by_tag.sort_by_key(|(_, t)| *t);
    // 刀 4 — own `__cm_` bodies per class, resolved once for the
    // whole table (the per-class walk below merges parent chains).
    let all_class_names: Vec<&String> = class_names_by_tag.iter().map(|(n, _)| *n).collect();
    let own_methods = crate::ssa_lower_module_metadata_methods::collect_own_class_methods(
        ast,
        fn_table,
        &all_class_names,
    );
    let this_free_fids = collect_this_free_fids(ast, module, &own_methods, boxed_entries);
    let touches_private_fids = collect_touches_private_fids(ast, module, &own_methods);
    let facts = crate::ssa_lower_module_metadata_methods::MethodFidFacts {
        this_free: &this_free_fids,
        touches_private: &touches_private_fids,
    };
    let mut rows: Vec<(u32, ClassLayoutMeta)> = Vec::new();
    for (cname, tag) in &class_names_by_tag {
        let sid = match module.struct_layouts.iter().enumerate().find_map(|(i, _)| {
            aliases.get(*cname).and_then(|t| match t {
                Type::Obj(s) if s.0 as usize == i => Some(i),
                _ => None,
            })
        }) {
            Some(i) => i,
            // A GENERIC class has no alias sid — its instances live on
            // per-specialization sids (`inst_memo`), never on a class
            // sid. It still must push a row: the runtime indexes
            // `class_layouts` by `class_tag - 1`, so SKIPPING a tag
            // here shifted every later row one slot left — every class
            // sorted after the generic one answered with its
            // neighbor's layout (404-01 root, latent since the walk
            // was written). The row carries no fields (no instance
            // ever wears this tag) but does carry the method table —
            // the specialization rows below inherit it by clone.
            None => {
                let row = generic_class_placeholder_row(
                    ast,
                    fn_table,
                    boxed_entries,
                    &own_methods,
                    &facts,
                    cname,
                );
                rows.push((*tag, row));
                continue;
            }
        };
        let layout = &module.struct_layouts[sid];
        let mut child_offsets: Vec<u32> = Vec::new();
        let mut field_metadata: Vec<FieldMetaSpec> = Vec::new();
        for (i, (fname, fty)) in layout.iter().enumerate() {
            let off = OBJ_HEADER_SIZE as u32 + (i as u32) * 8;
            if fty.is_refcounted() {
                child_offsets.push(off);
            }
            // W-J Phase A3: per-field metadata for the reflection
            // consumers (Phase B `gOPD` struct cell arm / Phase C
            // `Object.keys`/`values`/`entries` / Phase D `inspect.rs`
            // Tag::Obj walker). Carried through to Phase A3b's
            // `.__class_fields_<i>` rodata emit.
            field_metadata.push(FieldMetaSpec {
                name: fname.clone(),
                offset: off,
                type_tag: ssa::field_type_tag_of(*fty),
            });
        }
        // 563-05 — the printed prefix is this name (or its `shown` part),
        // so a class expression's synth must not reach it.
        let display = crate::ast::class_display_name(ast, cname);
        let row = ClassLayoutMeta {
            class_name: display.to_string(),
            shown: crate::ast::injected_globals::url::shown_range(ast, cname, display),
            child_offsets,
            field_metadata,
            is_named: true,
            is_generic: false,
            methods: crate::ssa_lower_module_metadata_methods::resolve_class_methods(
                ast,
                &own_methods,
                boxed_entries,
                &facts,
                cname,
            ),
        };
        rows.push((*tag, row));
    }
    // 404-01 / 405-03 — each GENERIC class's method table and printed
    // name, for the per-factory rows `append_fresh_class_layouts`
    // emits: a factory row keeps the specialization's LAYOUT
    // (per-specialization field types — a `G<number>` k is a raw
    // i64, a `G<string>` k a refcounted ptr, and the cycle collector
    // / reflection must see the right one) but wears the class's
    // identity, which is what the any-lane method dispatch reading
    // `class_tag@+8` and the printed class name answer through.
    let generic_methods: GenericIdentities = class_names_by_tag
        .iter()
        .filter(|(cname, _)| !matches!(aliases.get(*cname), Some(Type::Obj(_))))
        .map(|(cname, _)| {
            let row = generic_class_placeholder_row(
                ast,
                fn_table,
                boxed_entries,
                &own_methods,
                &facts,
                cname,
            );
            ((*cname).clone(), (row.methods, row.shown))
        })
        .collect();
    // W-J Phase A0 — anonymous ObjectLit structs get their own
    // ClassLayoutMeta entries, in [`register_anonymous_struct_layouts`].
    rows.extend(register_anonymous_struct_layouts(
        class_name_to_tag,
        aliases,
        module,
        snapshot,
    ));
    // the %Proxy% constructor object: a name for the runtime's class
    // registry to answer, no fields and no methods
    if let Some(tag) = crate::ssa_lower_pass_0_5::proxy_ctor_tag(ast, class_name_to_tag) {
        let row = ClassLayoutMeta {
            class_name: "Proxy".to_string(),
            ..ClassLayoutMeta::reserved()
        };
        rows.push((tag, row));
    }
    anon::place(rows, snapshot.0.borrow().snapshot_end(), module);
    generic_methods
}

/// S2.38 — the receiver-free / bare-call-safe verdict per `__cm_`
/// body, extracted verbatim from [`populate_class_layouts`] under
/// the 200-line function rule (404-01 pushed the walk over).
/// K2b — the class-member FuncIds whose body reaches a private
/// element. The AST pass `class_private_touch` answered this by
/// function NAME while the arrows were still inline in the bodies;
/// this maps that set onto the SSA FuncIds the method table carries,
/// exactly as `collect_this_free_fids` maps its own by-name verdicts.
fn collect_touches_private_fids(
    ast: &crate::ast::Ast,
    module: &ssa::Module,
    own_methods: &OwnMethods,
) -> std::collections::HashSet<ssa::FuncId> {
    own_methods
        .values()
        .flatten()
        .map(|(_, fid, _)| *fid)
        .filter(|fid| {
            let name = module.funcs[fid.0 as usize].name.as_str();
            // A generic method's mono carries a `$$<spec>` suffix the
            // AST pass never saw.
            ast.private_touch_fns.contains(name)
                || name
                    .split_once("$$")
                    .is_some_and(|(base, _)| ast.private_touch_fns.contains(base))
        })
        .collect()
}

/// 404-01 — the row a GENERIC class (no alias sid) contributes: no
/// fields (no instance ever wears its tag — instances live on
/// per-specialization sids), but the class name and the method table,
/// re-targeted at the receiver-polymorphic twin instances. The same
/// method table dresses each generic FACTORY row (405-03), which is
/// why this builder serves both the named walk's placeholder and
/// the `generic_methods` map.
fn generic_class_placeholder_row(
    ast: &crate::ast::Ast,
    fn_table: &crate::ssa::FnTable,
    boxed_entries: &HashMap<ssa::FuncId, (ssa::FuncId, ssa::SigId)>,
    own_methods: &OwnMethods,
    facts: &crate::ssa_lower_module_metadata_methods::MethodFidFacts<'_>,
    cname: &str,
) -> ClassLayoutMeta {
    let methods = crate::ssa_lower_module_metadata_methods::resolve_class_methods(
        ast,
        own_methods,
        boxed_entries,
        facts,
        cname,
    );
    let display = crate::ast::class_display_name(ast, cname);
    ClassLayoutMeta {
        class_name: display.to_string(),
        shown: crate::ast::injected_globals::url::shown_range(ast, cname, display),
        child_offsets: Vec::new(),
        field_metadata: Vec::new(),
        is_named: true,
        is_generic: false,
        methods: crate::ssa_lower_module_metadata_methods::retarget_generic_class_methods(
            ast,
            fn_table,
            boxed_entries,
            cname,
            methods,
        ),
    }
}
