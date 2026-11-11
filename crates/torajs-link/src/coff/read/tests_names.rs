use torajs_pe::{
    AuxSectionDefinition, IMAGE_COMDAT_SELECT_ANY, IMAGE_COMDAT_SELECT_ASSOCIATIVE,
    IMAGE_FILE_MACHINE_AMD64, IMAGE_SCN_ALIGN_8BYTES, IMAGE_SCN_CNT_INITIALIZED_DATA,
    IMAGE_SCN_LNK_COMDAT, IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_CLASS_STATIC, ImportObjectHeader,
};

use super::comdat::Comdat;
use super::group::{SectionGroup, group_sections, section_group};
use super::import::{CoffImportError, ImportBy, ShortImport};
use super::object::CoffMemberObj;
use super::tests::{Sec, member, object, sym};
use crate::member_record::{MemberObject, SectionKind};

#[test]
fn comdat_sections_name_their_key_or_their_associate() {
    let comdat = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_LNK_COMDAT | IMAGE_SCN_ALIGN_8BYTES;
    let secs = [&b".data"[..], &b".xdata"[..]].map(|name| Sec {
        name,
        flags: comdat,
        data: vec![0; 8],
        relocs: vec![],
    });
    let def = |number, selection| {
        AuxSectionDefinition {
            length: 8,
            number_of_relocations: 0,
            number_of_linenumbers: 0,
            check_sum: 0,
            number,
            selection,
        }
        .to_bytes()
    };
    let syms = [
        sym(b".data", 0, 1, IMAGE_SYM_CLASS_STATIC, 1),
        def(1, IMAGE_COMDAT_SELECT_ANY),
        sym(b".xdata", 0, 2, IMAGE_SYM_CLASS_STATIC, 1),
        def(1, IMAGE_COMDAT_SELECT_ASSOCIATIVE),
        sym(b"key", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
    ];
    let o = object(&secs, &syms, b"");
    let obj = CoffMemberObj::parse(member(&o)).unwrap();
    assert_eq!(
        obj.comdats().unwrap(),
        [
            Comdat {
                section: 1,
                selection: IMAGE_COMDAT_SELECT_ANY,
                key: Some(4),
                associated: None,
            },
            Comdat {
                section: 2,
                selection: IMAGE_COMDAT_SELECT_ASSOCIATIVE,
                key: None,
                associated: Some(1),
            },
        ]
    );
    let r = obj.section_records();
    assert_eq!((r[1].kind, r[1].align_log2), (SectionKind::ReadOnly, 3));
}

#[test]
fn dollar_sections_group_by_base_in_name_order() {
    assert_eq!(section_group(b".CRT$XCU"), (&b".CRT"[..], &b"XCU"[..]));
    assert_eq!(section_group(b".tls"), (&b".tls"[..], &b""[..]));
    let names: [&[u8]; 7] = [
        b".text",
        b".CRT$XCU",
        b".tls$",
        b".CRT$XCA",
        b".tls",
        b".CRT$XCU",
        b".text$unlikely",
    ];
    let keyed: Vec<_> = names.iter().copied().enumerate().collect();
    let g = |name: &'static [u8], members: Vec<usize>| SectionGroup { name, members };
    assert_eq!(
        group_sections(&keyed),
        [
            g(b".text", vec![0, 6]),
            g(b".CRT", vec![3, 1, 5]),
            g(b".tls", vec![4, 2]),
        ]
    );
}

fn short_import(kind: u8, name_type: u8, names: &[u8]) -> Vec<u8> {
    let h = ImportObjectHeader {
        version: 0,
        machine: IMAGE_FILE_MACHINE_AMD64,
        time_date_stamp: 0,
        size_of_data: names.len() as u32,
        ordinal_or_hint: 7,
        flags: ImportObjectHeader::flags_of(kind, name_type),
    };
    [&h.to_bytes()[..], names].concat()
}

#[test]
fn a_short_import_names_its_symbols_and_what_the_loader_looks_up() {
    use torajs_pe::{
        IMPORT_OBJECT_CODE, IMPORT_OBJECT_DATA, IMPORT_OBJECT_NAME_EXPORTAS,
        IMPORT_OBJECT_NAME_UNDECORATE, IMPORT_OBJECT_ORDINAL,
    };
    let b = short_import(IMPORT_OBJECT_CODE, IMPORT_OBJECT_ORDINAL, b"F\0k.dll\0");
    let i = ShortImport::parse(&b).unwrap();
    assert_eq!((i.symbol, i.dll), (&b"F"[..], &b"k.dll"[..]));
    assert_eq!(i.defined_symbols(), [b"__imp_F".to_vec(), b"F".to_vec()]);
    assert_eq!(i.import_by(), ImportBy::Ordinal(7));

    let b = short_import(
        IMPORT_OBJECT_DATA,
        IMPORT_OBJECT_NAME_UNDECORATE,
        b"_v@8\0k.dll\0",
    );
    let i = ShortImport::parse(&b).unwrap();
    assert_eq!(i.defined_symbols(), [b"__imp__v@8".to_vec()]);
    assert_eq!(
        i.import_by(),
        ImportBy::Name {
            name: b"v",
            hint: 7
        }
    );

    let b = short_import(
        IMPORT_OBJECT_CODE,
        IMPORT_OBJECT_NAME_EXPORTAS,
        b"f\0k.dll\0g\0",
    );
    let i = ShortImport::parse(&b).unwrap();
    assert_eq!(
        i.import_by(),
        ImportBy::Name {
            name: b"g",
            hint: 7
        }
    );

    let b = short_import(IMPORT_OBJECT_CODE, IMPORT_OBJECT_NAME_EXPORTAS, b"f\0k.dll");
    assert_eq!(ShortImport::parse(&b), Err(CoffImportError::BadNames));
    let b = short_import(3, 0, b"f\0k.dll\0");
    assert_eq!(
        ShortImport::parse(&b),
        Err(CoffImportError::BadFlags { flags: 3 })
    );
}
