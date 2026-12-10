use super::*;
use crate::archives_merge::{merge_archive_indexes, parse_member_undef_externs};
use crate::format::MachOCpu;
use crate::macho::write::dyld_syms::dyld_lib_for;
use std::collections::BTreeSet;

#[test]
fn runtime_stand_ins_agree_with_archive_symbols() {
    let archive = merge_archive_indexes(torajs_rtimage_test::TORAJS_RUNTIME_IMAGE).unwrap();
    let mut defined: BTreeSet<_> = archive.symbols().map(|(name, _)| name).collect();
    let mut undefined = BTreeSet::new();
    for index in 0..archive.archive_count() {
        for member in archive.members(index) {
            undefined.extend(parse_member_undef_externs(&member).unwrap());
        }
    }
    let roster: BTreeSet<_> = StandIn::ALL.iter().map(|s| s.macho_name()).collect();
    assert_eq!(roster.len(), StandIn::ALL.len());
    // These definitions are supplied by the program's glue rather than an archive.
    // The allocator hooks bind directly to the program's own layouts.
    let program_only = [
        StandIn::__torajs_obj_alloc,
        StandIn::__torajs_obj_drop_sized,
    ];
    let program_only_names = program_only.map(StandIn::macho_name);
    let entry = entry::<crate::format::MachO>();
    for name in program_only_names.into_iter().chain([entry.spelled()]) {
        assert!(
            !defined.contains(name) && !undefined.contains(name),
            "{name}"
        );
    }

    let missing = |defined: &BTreeSet<&str>, undefined: &BTreeSet<String>| {
        roster
            .iter()
            .copied()
            .filter(|name| !program_only_names.contains(name))
            .filter(|name| !defined.contains(name) && !undefined.contains(*name))
            .collect::<Vec<_>>()
    };

    // macOS arm64's SDK usr/lib/system/libsystem_c.tbd exports these
    // compiler-inserted imports. This archive check sees more members
    // than the linker retains, so this list does not modify dyld binding.
    let platform_imports = ["___assert_rtn", "___stack_chk_fail", "___stack_chk_guard"];
    let unrecognized = |defined: &BTreeSet<&str>, undefined: &BTreeSet<String>| {
        undefined
            .iter()
            .map(String::as_str)
            .filter(|name| !defined.contains(name) && dyld_lib_for(name, MachOCpu::Arm64).is_none())
            .filter(|name| !platform_imports.contains(name))
            .filter(|name| !roster.contains(name))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };

    let absent = missing(&defined, &undefined);
    let undeclared = unrecognized(&defined, &undefined);
    assert!(
        absent.is_empty() && undeclared.is_empty(),
        "stand-ins missing from the archive: {absent:?}; unresolved runtime imports missing from the roster: {undeclared:?}"
    );

    // A real runtime import must still be required. Remove it from the
    // measured symbol sets, then check that the same predicate finds it.
    let layout_table = StandIn::__torajs_class_layouts.macho_name();
    assert!(undefined.remove(layout_table));
    defined.remove(layout_table);
    assert_eq!(missing(&defined, &undefined), [layout_table]);

    let unknown = "___torajs_unrecognized_archive_import";
    assert!(undefined.insert(unknown.into()));
    assert_eq!(unrecognized(&defined, &undefined), [unknown]);
}

#[test]
fn entry_is_spelled_main_on_every_format() {
    use crate::format::{Elf64, MachO, Pe};
    for def in [entry::<MachO>(), entry::<Elf64>(), entry::<Pe>()] {
        assert_eq!(def.spelled(), "_main");
        assert_eq!(def.symbol().made(), Made::Entry);
        assert!(!def.stripped_build_drops_row());
    }
}

#[test]
fn each_definition_entry_records_itself_and_keys_by_spelling() {
    use crate::format::MachO;
    let program = program_symbol(ProgramName::TopLevel);
    let stand = stand_in::<MachO>(StandIn::__torajs_then_twins);
    let placeholder = Definition::placeholder(ImageName::read("_x"));
    assert_eq!(
        program.symbol().made(),
        Made::Program(ProgramKind::TopLevel)
    );
    assert_eq!(stand.symbol().made(), Made::StandIn);
    assert_eq!(entry::<MachO>().symbol().made(), Made::Entry);
    assert_eq!(placeholder.symbol().made(), Made::Image);

    let reference = c_symbol::<MachO>("__torajs_then_twins");
    assert_eq!(reference.made(), Made::C);
    assert_eq!(*stand.symbol(), reference);
    assert!(stand.stripped_build_drops_row());
    assert!(!placeholder.stripped_build_drops_row());
}
