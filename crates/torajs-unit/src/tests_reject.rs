use alloc::string::ToString;

use crate::tests::sample;
use crate::tests_layout::{header_word, row_word};
use crate::*;

fn parse_err(unit: &Unit) -> UnitError {
    UnitView::parse(&unit.write()).unwrap_err()
}

#[test]
fn bad_magic() {
    let mut bytes = sample().write();
    bytes[0] ^= 1;
    assert_eq!(UnitView::parse(&bytes).unwrap_err(), UnitError::BadMagic);
}

#[test]
fn bad_version() {
    for v in [5u32, 6, 8] {
        let mut bytes = sample().write();
        bytes[8..12].copy_from_slice(&v.to_le_bytes());
        assert_eq!(
            UnitView::parse(&bytes).unwrap_err(),
            UnitError::BadVersion(v)
        );
    }
}

#[test]
fn external_target_tags_are_checked() {
    for kind in [5u32, 11] {
        let mut bytes = sample().write();
        let at = row_word(&bytes, Section::Relocs, 3, 2);
        bytes[at..at + 4].copy_from_slice(&kind.to_le_bytes());
        assert_eq!(
            UnitView::parse(&bytes).unwrap_err(),
            UnitError::BadCode {
                section: Section::Relocs,
                row: 3
            }
        );
    }
}

#[test]
fn every_proper_prefix_is_truncated() {
    let bytes = sample().write();
    for len in 0..bytes.len() {
        assert_eq!(
            UnitView::parse(&bytes[..len]).unwrap_err(),
            UnitError::Truncated,
            "prefix of {len} bytes"
        );
    }
}

#[test]
fn reloc_past_the_functions() {
    let mut unit = sample();
    unit.functions[1].relocs[0].target = RelocTarget::Func(3);
    let row = 6;
    let section = Section::Relocs;
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });
}

#[test]
fn reloc_past_the_strings() {
    let mut unit = sample();
    unit.functions[0].relocs[1].target = RelocTarget::StaticStr(2);
    let (section, row) = (Section::Relocs, 1);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });
}

#[test]
fn method_of_a_missing_class() {
    let mut unit = sample();
    unit.methods[2].class = 2;
    let (section, row) = (Section::Methods, 2);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });
}

#[test]
fn other_dangling_indices() {
    let mut unit = sample();
    unit.init = 3;
    assert_eq!(parse_err(&unit), UnitError::BadHeader);

    let mut unit = sample();
    unit.signatures[0].params[1] = 3;
    let (section, row) = (Section::TypeLists, 1);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });

    let mut unit = sample();
    unit.classes[0].parent = Some(5);
    let (section, row) = (Section::Classes, 0);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });

    let mut unit = sample();
    unit.exports[2].target = ExportTarget::Data(2);
    let (section, row) = (Section::Exports, 2);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });
}

#[test]
fn tag_outside_the_unit_range() {
    let mut unit = sample();
    unit.anon_layouts[1].tag = 216;
    let (section, row) = (Section::AnonLayouts, 1);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });
}

#[test]
fn values_a_row_cannot_hold() {
    let mut unit = sample();
    unit.functions[0].loops[1].end = 33;
    let (section, row) = (Section::Loops, 1);
    assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });

    let mut unit = sample();
    unit.functions[1].relocs[1].offset = 9;
    let (section, row) = (Section::Relocs, 7);
    assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });

    let mut unit = sample();
    unit.data[0].size = 0;
    let (section, row) = (Section::Data, 0);
    assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });
}

#[test]
fn bad_codes_and_names_in_the_bytes() {
    let unit = sample();
    let bytes = unit.write();
    let view = UnitView::parse(&bytes).unwrap();
    // the kind and static words of the methods
    let section = Section::Methods;
    for (row, word) in [(0, 4), (2, 5)] {
        let at = row_word(&bytes, section, row, word);
        let mut bad = bytes.clone();
        bad[at..at + 4].copy_from_slice(&9u32.to_le_bytes());
        let row = row as u32;
        assert_eq!(
            UnitView::parse(&bad).unwrap_err(),
            UnitError::BadCode { section, row }
        );
    }

    // the first dep's name follows the unit name in the names pool
    let first_dep: DepRow = view.row(0);
    let at = header_word(&bytes, 10) as usize + unit.name.len();
    assert_eq!(&bytes[at..at + first_dep.name.len()], b"stream");
    let mut bad = bytes.clone();
    bad[at] = 0xff;
    let (section, row) = (Section::Deps, 0);
    assert_eq!(
        UnitView::parse(&bad).unwrap_err(),
        UnitError::BadUtf8 { section, row }
    );
}

#[test]
fn errors_display() {
    let e = UnitError::BadIndex {
        section: Section::Relocs,
        row: 4,
    };
    assert_eq!(e.to_string(), "Relocs row 4 points outside the unit");
    assert_eq!(
        UnitError::BadVersion(3).to_string(),
        "unsupported torajs unit version 3"
    );
    let e = UnitError::BadOrder {
        section: Section::Fields,
        row: 2,
    };
    assert_eq!(e.to_string(), "Fields row 2 is out of order");
}

#[test]
fn data_relocations() {
    let mut unit = sample();
    unit.data_relocs[1].offset = 9;
    let (section, row) = (Section::DataRelocs, 1);
    assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });

    let mut unit = sample();
    unit.data_relocs[0].kind = RelocKind::Pc32;
    let row = 0;
    assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });

    let mut unit = sample();
    unit.data_relocs[0].target = RelocTarget::StaticStr(2);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });

    let mut unit = sample();
    unit.data_relocs[0].data = 2;
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });
}

#[test]
fn data_and_class_references() {
    let mut unit = sample();
    unit.data[0].ty = Some(3);
    let (section, row) = (Section::Data, 0);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });

    for align in [0, 12] {
        let mut unit = sample();
        unit.data[0].align = align;
        assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });
    }

    let mut unit = sample();
    unit.classes[0].drop = Some(3);
    let section = Section::Classes;
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });
}

#[test]
fn version_3_rows() {
    let mut unit = sample();
    unit.methods[1].adapter = 3;
    let (section, row) = (Section::Methods, 1);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });

    let mut unit = sample();
    unit.methods[2].twin = Some(3);
    let row = 2;
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });

    let mut unit = sample();
    unit.signatures[1].ssa_params[0] = 3;
    let (section, row) = (Section::TypeLists, 4);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });

    let mut unit = sample();
    unit.signatures[1].ssa_ret = 3;
    let (section, row) = (Section::Signatures, 1);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });

    let mut unit = sample();
    unit.classes[0].fields[0].ty = Some(3);
    let (section, row) = (Section::Fields, 0);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });
}

#[test]
fn a_name_row_source_is_a_string() {
    let mut unit = sample();
    unit.fn_names[1].source = Some(2);
    let (section, row) = (Section::FnNames, 1);
    assert_eq!(parse_err(&unit), UnitError::BadIndex { section, row });
}

#[test]
fn shown_must_lie_inside_the_name() {
    let section = Section::Classes;
    for shown in [(0, 4), (2, 2), (u32::MAX, 0x1_0000)] {
        let mut unit = sample();
        unit.classes[1].shown = Some(shown);
        let row = 1;
        assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });
    }
    // a range that splits a character
    let mut unit = sample();
    unit.classes[1].name = "Sé".into();
    unit.classes[1].shown = Some((0, 2));
    let row = 1;
    assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });
}

#[test]
fn version_3_codes_in_the_bytes() {
    let bytes = sample().write();
    let cases = [
        (Section::Methods, 0, 8, 16),
        (Section::Fields, 1, 4, 256),
        (Section::Classes, 0, 8, 2),
        (Section::Classes, 1, 9, 2),
    ];
    for (section, row, word, v) in cases {
        let at = row_word(&bytes, section, row, word);
        let mut bad = bytes.clone();
        bad[at..at + 4].copy_from_slice(&u32::to_le_bytes(v));
        let row = row as u32;
        assert_eq!(
            UnitView::parse(&bad).unwrap_err(),
            UnitError::BadCode { section, row },
            "{section:?} word {word}"
        );
    }
}

#[test]
fn string_lengths_count_code_units() {
    let mut unit = sample();
    unit.strings[0].length = 10;
    let (section, row) = (Section::Strings, 0);
    assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });

    let mut unit = sample();
    unit.strings[1].length = 4;
    let row = 1;
    assert_eq!(parse_err(&unit), UnitError::BadCode { section, row });
}
