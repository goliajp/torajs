//! The tables the link bakes for the program (string literals,
//! vtables, class layouts, the fn-name and class-name registries,
//! baked regexes), laid out one after another, in the same order and
//! with the same alignment in every object format.
//!
//! The last four hold absolute pointers, which a loader that moves the
//! image has to adjust: [`PointerTables`] is that run on its own, so a
//! format that keeps those slots apart from the rest of its read-only
//! data (Mach-O's `__DATA_CONST`) lays it where it needs it. A format
//! that keeps all six in one run lays [`ProgramTables`]. Either way the
//! layout names every pointer slot and its target, and the caller
//! decides what each slot holds and what the loader is told about it.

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
use crate::format::ObjectFormat;
use crate::link_config::{LinkConfig, UserBakedRegexEntry};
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

/// One pointer slot: where it is, counted from the start of the run or
/// segment holding it, and where its target is, counted from the image
/// base.
pub type PointerSlot = (u64, u64);

/// The tables whose slots hold absolute pointers: class layouts, the
/// fn-name table, the class-name table, the baked regexes, in that
/// order.
#[derive(Debug, Clone, Default)]
pub struct PointerTables {
    pub class_layouts: UserClassLayoutsLayout,
    pub fn_names: FnNameTableLayout,
    pub class_names: ClassNameTableLayout,
    pub regex: UserRegexBakedLayout,
    /// Byte size of the four, back to back.
    pub total: u32,
}

/// Lay the pointer tables out from `cursor` (their file offset) at
/// `vaddr`.
pub fn lay_pointer_tables<F>(cfg: &LinkConfig<F>, cursor: u32, vaddr: u64) -> PointerTables {
    let (mut c, mut v) = (cursor, vaddr);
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
            fn_addr_sym: crate::symbol::program_symbol(crate::symbol::ProgramName::FnAddr(
                e.func_id.0,
            ))
            .symbol()
            .clone(),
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
    PointerTables {
        class_layouts,
        fn_names,
        class_names,
        regex,
        total: c - cursor,
    }
}

impl PointerTables {
    /// Define the symbols the four tables carry.
    pub fn apply_overrides<F: ObjectFormat>(&self, syms: &mut SymTable) {
        apply_user_class_layouts_overrides::<F>(&self.class_layouts, syms);
        apply_fn_name_table_overrides::<F>(&self.fn_names, syms);
        apply_class_name_table_overrides::<F>(&self.class_names, syms);
        apply_user_regex_baked_overrides(&self.regex, syms);
    }

    /// Every pointer slot of each table, in table order and within one
    /// table in its payload's order: the slot's offset from
    /// `seg_vmaddr`, and the target's from `image_base`.
    pub fn rebase_targets(
        &self,
        fn_vaddrs: &[u64],
        strings: &UserStringsLayout,
        seg_vmaddr: u64,
        image_base: u64,
    ) -> [Vec<PointerSlot>; 4] {
        [
            compute_class_layouts_rebase_targets(
                &self.class_layouts,
                fn_vaddrs,
                seg_vmaddr,
                image_base,
            ),
            fn_name_table_rebase_targets_from_layouts(
                &self.fn_names,
                fn_vaddrs,
                strings,
                seg_vmaddr,
                image_base,
            ),
            class_name_table_rebase_targets_from_layouts(
                &self.class_names,
                strings,
                seg_vmaddr,
                image_base,
            ),
            compute_user_regex_baked_rebase_targets(&self.regex, seg_vmaddr, image_base),
        ]
    }

    /// Each table's bytes, `slots[i]` the values its pointer slots hold
    /// in [`Self::rebase_targets`]' order.
    #[inline(never)]
    pub fn payloads(
        &self,
        regex_entries: &[UserBakedRegexEntry],
        slots: [&[u64]; 4],
    ) -> [Vec<u8>; 4] {
        let [class_lv, fn_name_lv, class_name_lv, regex_lv] = slots;
        [
            build_user_class_layouts_payload(&self.class_layouts, class_lv),
            build_fn_name_table_payload(&self.fn_names, fn_name_lv),
            build_class_name_table_payload(&self.class_names, class_name_lv),
            build_user_regex_baked_payload(&self.regex, regex_entries, regex_lv),
        ]
    }

    /// The four tables' sizes, in table order.
    fn sizes(&self) -> [u32; 4] {
        [
            self.class_layouts.total_size,
            self.fn_names.total_size,
            self.class_names.total_size,
            self.regex.total_size,
        ]
    }
}

/// All six tables in one run: strings, vtables, then the pointer
/// tables.
pub struct ProgramTables {
    pub strings: UserStringsLayout,
    pub vtables: UserVtablesLayout,
    pub pointers: PointerTables,
    /// Address of the first byte.
    pub vaddr: u64,
    /// Byte size of the whole run.
    pub total: u32,
    /// Every symbol the tables define.
    pub syms: SymTable,
}

/// Lay the tables out from `cursor` (their file offset) at `vaddr`.
pub fn lay_program_tables<F: ObjectFormat>(
    cfg: &LinkConfig<F>,
    cursor: u32,
    vaddr: u64,
) -> ProgramTables {
    let (mut c, mut v) = (cursor, vaddr);
    let strings = compute_user_strings_layout(&cfg.strings, c, v);
    (c, v) = (c + strings.total_size, v + u64::from(strings.total_size));
    let vtables = compute_user_vtables_layout(&cfg.vtable_globals, c, v);
    (c, v) = (c + vtables.total_size, v + u64::from(vtables.total_size));
    let pointers = lay_pointer_tables(cfg, c, v);
    c += pointers.total;
    let mut syms = SymTable::new();
    apply_user_string_overrides(&strings, &mut syms);
    apply_user_vtable_overrides(&vtables, &mut syms);
    pointers.apply_overrides::<F>(&mut syms);
    ProgramTables {
        strings,
        vtables,
        pointers,
        vaddr,
        total: c - cursor,
        syms,
    }
}

impl ProgramTables {
    /// Every pointer slot of the four pointer tables, in
    /// [`PointerTables::rebase_targets`]' order: the slot's offset from
    /// the run's first byte, and the target's from `image_base`.
    pub fn pointer_slots(&self, fn_vaddrs: &[u64], image_base: u64) -> [Vec<PointerSlot>; 4] {
        self.pointers
            .rebase_targets(fn_vaddrs, &self.strings, self.vaddr, image_base)
    }
}

/// The run's bytes, `t.total` of them, `slot_values[i]` the values the
/// pointer slots hold in [`ProgramTables::pointer_slots`]' order.
pub fn program_table_bytes<F>(
    cfg: &LinkConfig<F>,
    t: &ProgramTables,
    fn_vaddrs: &[u64],
    slot_values: [&[u64]; 4],
) -> Vec<u8> {
    let pointers = t.pointers.payloads(&cfg.baked_regex_entries, slot_values);
    let mut out = Vec::with_capacity(t.total as usize);
    let head = [
        (
            build_user_strings_payload(&cfg.strings, &t.strings),
            t.strings.total_size,
        ),
        (
            build_user_vtables_payload(&t.vtables, fn_vaddrs),
            t.vtables.total_size,
        ),
    ];
    for (bytes, size) in head
        .into_iter()
        .chain(pointers.into_iter().zip(t.pointers.sizes()))
    {
        assert_eq!(
            bytes.len(),
            size as usize,
            "a table's payload is not its layout's size"
        );
        out.extend_from_slice(&bytes);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::MachO;
    use crate::link_config::{UserClassNameEntry, UserStringEntry, UserStringKind};
    use crate::user_strings_layout::STR_HEADER_SIZE;

    fn cfg_with_one_class_name() -> LinkConfig<MachO> {
        LinkConfig {
            format: MachO::ARM64,
            user_loops: Default::default(),
            funcs: Vec::new(),
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[]).unwrap().into(),
            strings: vec![UserStringEntry {
                sym: crate::symbol::test_function("__torajs_str_lit_0"),
                bytes: b"Point".to_vec(),
                is_latin1: true,
                length: 5,
                kind: UserStringKind::StaticStr,
                payload_alias: Some(crate::symbol::test_function("__torajs_str_dyn_0")),
            }],
            data_globals: Vec::new(),
            vtable_globals: Vec::new(),
            class_layouts: Vec::new(),
            force_emit_class_layouts_globals: false,
            fn_name_globals: Vec::new(),
            force_emit_fn_name_globals: false,
            class_names: vec![UserClassNameEntry {
                class_tag: 1,
                name_ptr_sym: crate::symbol::test_symbol("__torajs_str_dyn_0"),
                name_len: 5,
                shown: (0, 0),
            }],
            force_emit_class_names_globals: false,
            baked_regex_entries: Vec::new(),
        }
    }

    /// A format that relocates the run instead of writing addresses
    /// needs each slot's offset to land on the bytes holding that
    /// slot's value.
    #[test]
    fn pointer_slots_index_the_bytes_they_fill() {
        let cfg = cfg_with_one_class_name();
        let (base, run_vaddr) = (0x40_0000, 0x40_1010);
        let t = lay_program_tables(&cfg, 0x10, run_vaddr);
        let slots = t.pointer_slots(&[], base);
        assert_eq!(slots.iter().map(Vec::len).sum::<usize>(), 1);
        let (slot_off, target_off) = slots[2][0];
        let name_vaddr = t.strings.entries[0].vaddr + u64::from(STR_HEADER_SIZE);
        assert_eq!(base + target_off, name_vaddr);
        let values = slots.map(|s| -> Vec<u64> { s.iter().map(|&(_, o)| base + o).collect() });
        let bytes = program_table_bytes(&cfg, &t, &[], values.each_ref().map(Vec::as_slice));
        assert_eq!(bytes.len(), t.total as usize);
        let at = slot_off as usize;
        let held = u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
        assert_eq!(held, name_vaddr);
    }
}
