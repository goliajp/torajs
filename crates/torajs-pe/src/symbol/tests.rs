use super::*;

fn main_sym() -> CoffSymbol {
    CoffSymbol {
        name: CoffSymbol::short_name(b"main").unwrap(),
        value: 0x10,
        section_number: 1,
        kind: IMAGE_SYM_DTYPE_FUNCTION << N_BTSHFT,
        storage_class: IMAGE_SYM_CLASS_EXTERNAL,
        number_of_aux_symbols: 0,
    }
}

#[test]
fn round_trips() {
    let s = main_sym();
    let b = s.to_bytes();
    assert_eq!(b, *b"main\0\0\0\0\x10\0\0\0\x01\0\x20\0\x02\0");
    assert_eq!(CoffSymbol::parse(&b), Ok(s));
    assert!(s.is_function());
    assert!(!s.is_common());
    assert_eq!(s.name(), Name::Short(b"main"));
    assert_eq!(
        CoffSymbol::parse(&b[..17]),
        Err(ParseError::Truncated { need: 18, got: 17 })
    );
}

#[test]
fn negative_section_numbers_round_trip() {
    let abs = CoffSymbol {
        section_number: IMAGE_SYM_ABSOLUTE,
        kind: IMAGE_SYM_TYPE_NULL,
        storage_class: IMAGE_SYM_CLASS_STATIC,
        ..main_sym()
    };
    let b = abs.to_bytes();
    assert_eq!(b[12..14], [0xff, 0xff]);
    assert_eq!(CoffSymbol::parse(&b), Ok(abs));
    assert!(!abs.is_function());
    let dbg = CoffSymbol {
        section_number: IMAGE_SYM_DEBUG,
        ..abs
    };
    assert_eq!(dbg.to_bytes()[12..14], [0xfe, 0xff]);
}

#[test]
fn long_names_and_commons() {
    let s = CoffSymbol {
        name: CoffSymbol::long_name(0x1234),
        section_number: IMAGE_SYM_UNDEFINED,
        value: 64,
        ..main_sym()
    };
    assert_eq!(s.name, [0, 0, 0, 0, 0x34, 0x12, 0, 0]);
    assert_eq!(s.name(), Name::Long(0x1234));
    assert!(s.is_common());
    assert_eq!(CoffSymbol::short_name(b""), None);
    assert_eq!(CoffSymbol::short_name(b"__imp_Write"), None);
    let full = CoffSymbol {
        name: CoffSymbol::short_name(b"12345678").unwrap(),
        ..main_sym()
    };
    assert_eq!(full.name(), Name::Short(b"12345678"));
}

#[test]
fn storage_classes_match_the_specification() {
    let classes = [
        (IMAGE_SYM_CLASS_END_OF_FUNCTION, 0xff),
        (IMAGE_SYM_CLASS_NULL, 0),
        (IMAGE_SYM_CLASS_AUTOMATIC, 1),
        (IMAGE_SYM_CLASS_EXTERNAL, 2),
        (IMAGE_SYM_CLASS_STATIC, 3),
        (IMAGE_SYM_CLASS_REGISTER, 4),
        (IMAGE_SYM_CLASS_EXTERNAL_DEF, 5),
        (IMAGE_SYM_CLASS_LABEL, 6),
        (IMAGE_SYM_CLASS_UNDEFINED_LABEL, 7),
        (IMAGE_SYM_CLASS_MEMBER_OF_STRUCT, 8),
        (IMAGE_SYM_CLASS_ARGUMENT, 9),
        (IMAGE_SYM_CLASS_STRUCT_TAG, 10),
        (IMAGE_SYM_CLASS_MEMBER_OF_UNION, 11),
        (IMAGE_SYM_CLASS_UNION_TAG, 12),
        (IMAGE_SYM_CLASS_TYPE_DEFINITION, 13),
        (IMAGE_SYM_CLASS_UNDEFINED_STATIC, 14),
        (IMAGE_SYM_CLASS_ENUM_TAG, 15),
        (IMAGE_SYM_CLASS_MEMBER_OF_ENUM, 16),
        (IMAGE_SYM_CLASS_REGISTER_PARAM, 17),
        (IMAGE_SYM_CLASS_BIT_FIELD, 18),
        (IMAGE_SYM_CLASS_BLOCK, 100),
        (IMAGE_SYM_CLASS_FUNCTION, 101),
        (IMAGE_SYM_CLASS_END_OF_STRUCT, 102),
        (IMAGE_SYM_CLASS_FILE, 103),
        (IMAGE_SYM_CLASS_SECTION, 104),
        (IMAGE_SYM_CLASS_WEAK_EXTERNAL, 105),
        (IMAGE_SYM_CLASS_CLR_TOKEN, 107),
    ];
    for (c, v) in classes {
        assert_eq!(c, v);
    }
    assert_eq!(IMAGE_SYM_DTYPE_NULL, 0);
    assert_eq!(IMAGE_SYM_DTYPE_POINTER, 1);
    assert_eq!(IMAGE_SYM_DTYPE_ARRAY, 3);
    assert_eq!(IMAGE_SYM_DTYPE_FUNCTION << N_BTSHFT, 0x20);
}
