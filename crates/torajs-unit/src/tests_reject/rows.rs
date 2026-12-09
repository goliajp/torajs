use super::parse_err;
use crate::tests::sample;
use crate::tests_layout::row_word;
use crate::*;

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
