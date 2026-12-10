use super::*;
use crate::format::{Elf64, MachO, Pe, c_name};
use core::hash::BuildHasher;
use std::collections::BTreeMap;
use std::hash::RandomState;
use torajs_codegen::reloc::CodegenHelper;
use torajs_core::ssa::RuntimeStatic;

fn static_names() -> Vec<MachoName> {
    (StandIn::ALL.iter().map(|&s| MachoName::from(s)))
        .chain(CodegenHelper::ALL.map(MachoName::from))
        .chain(RuntimeStatic::ALL.map(MachoName::from))
        .collect()
}

fn borrowed_and_owned<F: ObjectFormat>(macho: MachoName) -> (Symbol, Symbol) {
    let borrowed = c_symbol_static::<F>(macho);
    assert!(matches!(borrowed.spelling, Spelling::Static(_)));
    (borrowed, c_symbol::<F>(c_name(macho.spelled())))
}

fn spells_alike<F: ObjectFormat>() {
    let state = RandomState::new();
    for macho in static_names() {
        let (borrowed, owned) = borrowed_and_owned::<F>(macho);
        assert!(matches!(owned.spelling, Spelling::Owned(_)));
        assert_eq!(borrowed.spelled().as_bytes(), owned.spelled().as_bytes());
        assert_eq!(borrowed.made(), owned.made());
        assert_eq!(borrowed, owned);
        assert_eq!(borrowed.cmp(&owned), core::cmp::Ordering::Equal);
        assert_eq!(state.hash_one(&borrowed), state.hash_one(&owned));
        assert_eq!(state.hash_one(&borrowed), state.hash_one(owned.spelled()));
    }
}

#[test]
fn a_static_c_name_spells_as_the_owned_one_on_every_format() {
    spells_alike::<MachO>();
    spells_alike::<Elf64>();
    spells_alike::<Pe>();
}

#[test]
fn a_table_keyed_by_symbols_finds_either_spelling_and_its_text() {
    let macho = MachoName::from(StandIn::__torajs_then_twins);
    let (borrowed, owned) = borrowed_and_owned::<MachO>(macho);
    let mut table = BTreeMap::new();
    table.insert(borrowed, 1);
    assert_eq!(table.get(&owned), Some(&1));
    assert_eq!(table.get("___torajs_then_twins"), Some(&1));
    let by_hash: std::collections::HashMap<_, _> = [(owned, 2)].into();
    assert_eq!(by_hash.get(&c_symbol_static::<MachO>(macho)), Some(&2));
    assert_eq!(by_hash.get("___torajs_then_twins"), Some(&2));
}

#[test]
fn same_spelling_from_another_entry_is_the_same_symbol() {
    let program = program_symbol(ProgramName::ThenTwins).into_symbol();
    let stand = stand_in::<Elf64>(StandIn::__torajs_then_twins).into_symbol();
    assert_ne!(program.made(), stand.made());
    assert_eq!(program, stand);
    assert!(program.is_c::<Elf64>("__torajs_then_twins"));
}

fn is_c_agrees<F: ObjectFormat>(spelled: &str, c: &str) {
    let symbol = test_symbol(spelled);
    assert_eq!(
        symbol.is_c::<F>(c),
        symbol == c_symbol::<F>(c),
        "{spelled} against {c}"
    );
}

#[test]
fn is_c_answers_as_comparing_with_the_made_symbol() {
    let cases = [
        ("_foo", "foo"),
        ("foo", "foo"),
        ("_foo", "_foo"),
        ("__foo", "_foo"),
        ("foo", "foobar"),
        ("_foobar", "foo"),
        ("_foo", "foobar"),
        ("", ""),
        ("_", ""),
    ];
    for (spelled, c) in cases {
        is_c_agrees::<MachO>(spelled, c);
        is_c_agrees::<Elf64>(spelled, c);
        is_c_agrees::<Pe>(spelled, c);
    }
    assert!(test_symbol("_foo").is_c::<MachO>("foo"));
    assert!(!test_symbol("_foo").is_c::<Elf64>("foo"));
    assert!(test_symbol("foo").is_c::<Pe>("foo"));
}

#[test]
fn numbered_names_spell_as_formatting_them() {
    for n in [0, 7, 9, 10, 99, 100, 12345, u32::MAX] {
        let spelled = program_symbol(ProgramName::FnAddr(n));
        assert_eq!(spelled.spelled(), format!("__torajs_fn_{n}"));
        let text = spelling::numbered("___torajs_baked_regex_states_", n);
        assert_eq!(&*text, format!("___torajs_baked_regex_states_{n}"));
    }
    assert_eq!(
        program_symbol(ProgramName::Vtable("A")).spelled(),
        "__vtable_A"
    );
}

#[test]
fn an_owned_function_name_defines_as_the_borrowed_one() {
    for (name, local) in [("f", false), (".Lx", true), ("___torajs_x", false)] {
        let owned = program_function(name.to_string(), local);
        let borrowed = program_symbol(ProgramName::Fn {
            name: SsaName(name),
            local,
        });
        assert_eq!(owned, borrowed);
        assert_eq!(owned.symbol().made(), borrowed.symbol().made());
        assert_eq!(
            owned.stripped_build_drops_row(),
            borrowed.stripped_build_drops_row()
        );
    }
}

#[test]
#[should_panic(expected = "not a Mach-O C symbol")]
fn a_bare_c_name_is_no_macho_name() {
    let _ = MachoName::literal(std::hint::black_box("torajs_x"));
}

#[test]
fn a_symbol_is_a_spelling_and_a_mark() {
    assert_eq!(core::mem::size_of::<Symbol>(), 32);
}
