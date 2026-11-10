//! The tables the link bakes for the program (string literals,
//! vtables, class layouts, the fn-name and class-name registries,
//! baked regexes), laid out one after another in the read-only
//! segment. The layouts are the ones the Mach-O link uses; where that
//! link leaves a pointer slot to dyld's chained fixups, this one
//! writes the absolute address, since the executable sits at a fixed
//! address.

use crate::class_name_table_layout::{
    ClassNameTableEntryLayout, ClassNameTableLayout, apply_class_name_table_overrides,
    build_class_name_table_payload, class_name_table_rebase_targets_from_layouts,
    compute_class_name_table_layout,
};
use crate::fn_name_table_layout::{
    FnNameTableEntryLayout, FnNameTableLayout, apply_fn_name_table_overrides,
    build_fn_name_table_payload, compute_fn_name_table_layout,
    fn_name_table_rebase_targets_from_layouts,
};
use crate::format::{Elf64, ObjectFormat};
use crate::link_config::LinkConfig;
use crate::resolve::SymTable;
use crate::user_class_layouts_layout::{
    UserClassLayoutsLayout, apply_user_class_layouts_overrides, build_user_class_layouts_payload,
    compute_class_layouts_rebase_targets, compute_user_class_layouts_layout,
};
use crate::user_regex_baked_layout::{
    UserRegexBakedLayout, apply_user_regex_baked_overrides, build_user_regex_baked_payload,
    compute_user_regex_baked_layout, compute_user_regex_baked_rebase_targets,
};
use crate::user_strings_emit::{apply_user_string_overrides, build_user_strings_payload};
use crate::user_strings_layout::{UserStringsLayout, compute_user_strings_layout};
use crate::user_vtables_layout::{
    UserVtablesLayout, apply_user_vtable_overrides, build_user_vtables_payload,
    compute_user_vtables_layout,
};

pub struct Tables {
    strings: UserStringsLayout,
    vtables: UserVtablesLayout,
    class_layouts: UserClassLayoutsLayout,
    fn_names: FnNameTableLayout,
    class_names: ClassNameTableLayout,
    regex: UserRegexBakedLayout,
    /// Address of the first byte.
    pub vaddr: u64,
    /// Byte size of the whole region.
    pub total: u32,
    /// Every symbol the tables define.
    pub syms: SymTable,
}

/// Lay the tables out from `cursor` (their offset in the segment's
/// bytes) at `vaddr`.
pub fn lay_tables(cfg: &LinkConfig<Elf64>, cursor: u32, vaddr: u64) -> Tables {
    let (mut c, mut v) = (cursor, vaddr);
    let strings = compute_user_strings_layout(&cfg.strings, c, v);
    (c, v) = (c + strings.total_size, v + u64::from(strings.total_size));
    let vtables = compute_user_vtables_layout(&cfg.vtable_globals, c, v);
    (c, v) = (c + vtables.total_size, v + u64::from(vtables.total_size));
    let class_layouts = compute_user_class_layouts_layout(
        &cfg.class_layouts,
        c,
        v,
        cfg.force_emit_class_layouts_globals,
    );
    (c, v) = (
        c + class_layouts.total_size,
        v + u64::from(class_layouts.total_size),
    );
    let fn_entries = cfg
        .fn_name_globals
        .iter()
        .map(|e| FnNameTableEntryLayout {
            fn_addr_sym: e.fn_addr_sym.clone(),
            name_ptr_sym: e.name_ptr_sym.clone(),
            name_len: e.name_len,
            arity: e.arity,
            src_ptr_sym: e.src_ptr_sym.clone(),
            src_len: e.src_len,
        })
        .collect();
    let fn_names = compute_fn_name_table_layout(fn_entries, c, v, cfg.force_emit_fn_name_globals);
    (c, v) = (c + fn_names.total_size, v + u64::from(fn_names.total_size));
    let mut class_entries: Vec<ClassNameTableEntryLayout> = cfg
        .class_names
        .iter()
        .map(|e| ClassNameTableEntryLayout {
            class_tag: e.class_tag,
            name_ptr_sym: e.name_ptr_sym.clone(),
            name_len: e.name_len,
            shown: e.shown,
        })
        .collect();
    // the runtime binary-searches the table by tag
    class_entries.sort_by_key(|e| e.class_tag);
    let class_names =
        compute_class_name_table_layout(class_entries, c, v, cfg.force_emit_class_names_globals);
    (c, v) = (
        c + class_names.total_size,
        v + u64::from(class_names.total_size),
    );
    let regex = compute_user_regex_baked_layout(&cfg.baked_regex_entries, c, v);
    c += regex.total_size;
    let mut syms = SymTable::new();
    apply_user_string_overrides(&strings, &mut syms);
    apply_user_vtable_overrides(&vtables, &mut syms);
    apply_user_class_layouts_overrides::<Elf64>(&class_layouts, &mut syms);
    apply_fn_name_table_overrides::<Elf64>(&fn_names, &mut syms);
    apply_class_name_table_overrides::<Elf64>(&class_names, &mut syms);
    apply_user_regex_baked_overrides(&regex, &mut syms);
    Tables {
        strings,
        vtables,
        class_layouts,
        fn_names,
        class_names,
        regex,
        vaddr,
        total: c - cursor,
        syms,
    }
}

/// The region's bytes, `t.total` of them.
pub fn table_bytes(cfg: &LinkConfig<Elf64>, t: &Tables, fn_vaddrs: &[u64]) -> Vec<u8> {
    let base = Elf64::IMAGE_BASE;
    // a chained-fixup target is the address's offset from the image
    // base; the static executable stores the address itself
    let absolute = |targets: Vec<(u64, u64)>| -> Vec<u64> {
        targets.into_iter().map(|(_, off)| base + off).collect()
    };
    let class_lv = absolute(compute_class_layouts_rebase_targets(
        &t.class_layouts,
        fn_vaddrs,
        t.vaddr,
        base,
    ));
    let fn_name_lv = absolute(fn_name_table_rebase_targets_from_layouts(
        &t.fn_names,
        fn_vaddrs,
        &t.strings,
        t.vaddr,
        base,
    ));
    let class_name_lv = absolute(class_name_table_rebase_targets_from_layouts(
        &t.class_names,
        &t.strings,
        t.vaddr,
        base,
    ));
    let regex_lv = absolute(compute_user_regex_baked_rebase_targets(
        &t.regex, t.vaddr, base,
    ));
    let parts: [(Vec<u8>, u32); 6] = [
        (
            build_user_strings_payload(&cfg.strings, &t.strings),
            t.strings.total_size,
        ),
        (
            build_user_vtables_payload(&t.vtables, fn_vaddrs),
            t.vtables.total_size,
        ),
        (
            build_user_class_layouts_payload(&t.class_layouts, &class_lv),
            t.class_layouts.total_size,
        ),
        (
            build_fn_name_table_payload(&t.fn_names, &fn_name_lv),
            t.fn_names.total_size,
        ),
        (
            build_class_name_table_payload(&t.class_names, &class_name_lv),
            t.class_names.total_size,
        ),
        (
            build_user_regex_baked_payload(&t.regex, &cfg.baked_regex_entries, &regex_lv),
            t.regex.total_size,
        ),
    ];
    let mut out = Vec::with_capacity(t.total as usize);
    for (bytes, size) in parts {
        assert_eq!(
            bytes.len(),
            size as usize,
            "a table's payload is not its layout's size"
        );
        out.extend_from_slice(&bytes);
    }
    out
}
