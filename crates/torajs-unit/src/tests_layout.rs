//! Refusals of the header, the region layout and the packing order of
//! names, byte runs and lists.

use alloc::vec::Vec;

use crate::tests::sample;
use crate::*;

pub(crate) fn header_word(bytes: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(bytes[8 + 4 * i..12 + 4 * i].try_into().unwrap())
}

pub(crate) fn set_header_word(bytes: &mut [u8], i: usize, v: u32) {
    bytes[8 + 4 * i..12 + 4 * i].copy_from_slice(&v.to_le_bytes());
}

/// The byte offset of word `w` of row `row` of `s`.
pub(crate) fn row_word(bytes: &[u8], s: Section, row: usize, w: usize) -> usize {
    let at = HEADER_LEN + 8 * s as usize;
    let off = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    off + 4 * (row * s.width() + w)
}

pub(crate) fn add_to_word(bytes: &mut [u8], at: usize, delta: i64) {
    let v = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let v = u32::try_from(v as i64 + delta).unwrap();
    bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn add_to_header(bytes: &mut [u8], i: usize, delta: i64) {
    add_to_word(bytes, 8 + 4 * i, delta);
}

fn add_to_row(bytes: &mut [u8], s: Section, row: usize, w: usize, delta: i64) {
    let at = row_word(bytes, s, row, w);
    add_to_word(bytes, at, delta);
}

fn parse_edited(edit: impl FnOnce(&mut Vec<u8>)) -> UnitError {
    let mut bytes = sample().write();
    edit(&mut bytes);
    UnitView::parse(&bytes).unwrap_err()
}

#[test]
fn bad_header_codes() {
    assert_eq!(
        parse_edited(|b| set_header_word(b, 1, 3)),
        UnitError::BadHeader
    );
    assert_eq!(
        parse_edited(|b| set_header_word(b, 2, 4)),
        UnitError::BadHeader
    );
    assert_eq!(
        parse_edited(|b| set_header_word(b, 14, 17)),
        UnitError::BadHeader
    );
}

/// The sample without the rows that hold tags.
fn tagless(tags: core::ops::Range<u32>) -> Unit {
    let mut unit = sample();
    unit.tags = tags;
    unit.classes.clear();
    unit.methods.clear();
    unit.anon_layouts.clear();
    unit.exports.remove(0);
    unit
}

#[test]
fn a_unit_may_own_no_tags() {
    let unit = tagless(300..300);
    let bytes = unit.write();
    let view = UnitView::parse(&bytes).unwrap();
    assert!(view.tags().is_empty());
    assert_eq!(view.to_unit(), unit);

    let mut unit = tagless(300..300);
    unit.anon_layouts.push(AnonLayout {
        shape: "{}".into(),
        tag: 300,
    });
    let (section, row) = (Section::AnonLayouts, 0);
    let err = UnitView::parse(&unit.write()).unwrap_err();
    assert_eq!(err, UnitError::BadIndex { section, row });
}

#[test]
fn tag_range_ending_before_its_start() {
    let unit = tagless(core::ops::Range {
        start: 216,
        end: 200,
    });
    let err = UnitView::parse(&unit.write()).unwrap_err();
    assert_eq!(err, UnitError::BadHeader);
}

#[test]
fn judgments_must_stay_empty() {
    // zero-width rows: the table entry alone says there is one
    let at = HEADER_LEN + 8 * Section::Judgments as usize + 4;
    let err = parse_edited(|b| b[at..at + 4].copy_from_slice(&1u32.to_le_bytes()));
    assert_eq!(err, UnitError::BadHeader);
}

#[test]
fn unit_name_outside_the_names() {
    let err = parse_edited(|b| {
        let v = header_word(b, 11) + 1;
        set_header_word(b, 7, v)
    });
    assert_eq!(err, UnitError::BadHeader);
    let err = parse_edited(|b| {
        let v = header_word(b, 13) + 1;
        set_header_word(b, 9, v)
    });
    assert_eq!(err, UnitError::BadHeader);
}

#[test]
fn row_count_whose_length_overflows() {
    let at = HEADER_LEN + 8 * Section::Functions as usize + 4;
    let err = parse_edited(|b| b[at..at + 4].copy_from_slice(&0x1000_0000u32.to_le_bytes()));
    assert_eq!(err, UnitError::Truncated);
}

#[test]
fn regions_must_be_packed() {
    let deps_off = HEADER_LEN + 8 * Section::Deps as usize;
    assert_eq!(
        parse_edited(|b| add_to_word(b, deps_off, 4)),
        UnitError::BadLayout
    );
    // a later section starting inside the one before it
    let fields_off = HEADER_LEN + 8 * Section::Fields as usize;
    assert_eq!(
        parse_edited(|b| add_to_word(b, fields_off, -4)),
        UnitError::BadLayout
    );
    assert_eq!(
        parse_edited(|b| add_to_header(b, 10, -4)),
        UnitError::BadLayout
    );
    assert_eq!(
        parse_edited(|b| add_to_header(b, 12, 1)),
        UnitError::BadLayout
    );
    assert_eq!(parse_edited(|b| b.push(0)), UnitError::BadLayout);
}

#[test]
fn unit_name_and_facts_come_first() {
    let err = parse_edited(|b| {
        set_header_word(b, 6, 1);
        add_to_header(b, 7, -1);
    });
    assert_eq!(err, UnitError::BadLayout);
    let err = parse_edited(|b| {
        set_header_word(b, 8, 1);
        add_to_header(b, 9, -1);
    });
    assert_eq!(err, UnitError::BadLayout);
}

#[test]
fn names_and_byte_runs_in_row_order() {
    // the first dep's name starts one byte late
    let err = parse_edited(|b| {
        let at = row_word(b, Section::Deps, 0, 0);
        add_to_word(b, at, 1);
        add_to_word(b, at + 4, -1);
    });
    let (section, row) = (Section::Deps, 0);
    assert_eq!(err, UnitError::BadOrder { section, row });

    let err = parse_edited(|b| add_to_row(b, Section::Data, 1, 4, -1));
    let (section, row) = (Section::Data, 1);
    assert_eq!(err, UnitError::BadOrder { section, row });

    // the last name leaves a byte no row names
    let err = parse_edited(|b| add_to_row(b, Section::ScanFacts, 1, 1, -1));
    assert_eq!(err, UnitError::BadLayout);
    let err = parse_edited(|b| add_to_row(b, Section::ScanFacts, 1, 3, 1));
    assert_eq!(
        err,
        UnitError::BadIndex {
            section: Section::ScanFacts,
            row: 1
        }
    );
    let err = parse_edited(|b| {
        let at = row_word(b, Section::ScanFacts, 0, 3);
        add_to_word(b, at, -1);
    });
    let (section, row) = (Section::ScanFacts, 1);
    assert_eq!(err, UnitError::BadOrder { section, row });
}

#[test]
fn lists_follow_one_another() {
    // the second class's fields overlap the first's
    let err = parse_edited(|b| add_to_row(b, Section::Classes, 1, 6, -1));
    let (section, row) = (Section::Classes, 1);
    assert_eq!(err, UnitError::BadOrder { section, row });

    // a gap before the second function's relocations
    let err = parse_edited(|b| {
        add_to_row(b, Section::Functions, 0, 15, -1);
    });
    let (section, row) = (Section::Functions, 1);
    assert_eq!(err, UnitError::BadOrder { section, row });

    // an empty list at the wrong start
    let err = parse_edited(|b| add_to_row(b, Section::Signatures, 1, 1, -1));
    let (section, row) = (Section::Signatures, 1);
    assert_eq!(err, UnitError::BadOrder { section, row });

    // rows no list covers
    let err = parse_edited(|b| add_to_row(b, Section::Classes, 1, 7, -1));
    let (section, row) = (Section::Fields, 2);
    assert_eq!(err, UnitError::BadOrder { section, row });
}

#[test]
fn the_header_hash_reads_without_a_parse_and_accepted_skips_the_rows() {
    let unit = sample();
    let mut bytes: Vec<u8> = unit.write();
    assert_eq!(header_source_hash(&bytes), Some(unit.source_hash));
    assert_eq!(header_source_hash(&bytes[..HEADER_LEN - 1]), None);
    // a row `parse` refuses: `accepted` reads the header and extents only
    let at = row_word(&bytes, Section::Classes, 1, 7);
    add_to_word(&mut bytes, at, -1);
    assert!(UnitView::parse(&bytes).is_err());
    let view = UnitView::accepted(&bytes).unwrap();
    assert_eq!(view.source_hash(), &unit.source_hash);
    assert!(UnitView::accepted(&bytes[..bytes.len() - 1]).is_err());
}
