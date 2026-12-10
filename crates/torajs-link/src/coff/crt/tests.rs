//! The synthesized code against what llvm-mc makes of `testdata/crt.s`
//! (`gen.sh` rebuilds it), and the members read back with the link's
//! own COFF reader.

use torajs_pe::{IMAGE_REL_AMD64_ADDR32NB, IMAGE_REL_AMD64_REL32};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::member_name::MemberName;

use super::code::*;
use super::*;
use crate::coff::read::object::CoffMemberObj;
use crate::member_record::{SymbolPlace, SymbolScope};

const CRT_OBJ: &[u8] = include_bytes!("testdata/crt.obj");
const ALL: [Code; 11] = [
    CHKSTK,
    FLOOR,
    CEIL,
    TRUNC,
    ROUND,
    STRLEN,
    STRNCMP,
    ATEXIT,
    EXIT,
    WRITE,
    MAIN_CRT_STARTUP,
];

/// What the link encodes for a prologue that pushes the registers
/// numbered `pushes`, in order, then subtracts `alloc` from rsp.
fn unwind_info(pushes: &[u8], alloc: u8) -> Vec<u8> {
    use torajs_codegen::unwind::{Prologue, Step};
    let mut steps = Vec::new();
    let mut end = 0u32;
    for &reg in pushes {
        // `push r8`..`push r15` take a REX prefix
        end += if reg < 8 { 1 } else { 2 };
        steps.push((end, Step::Push(reg)));
    }
    // `sub rsp, imm8`
    end += 4;
    steps.push((end, Step::Alloc(u32::from(alloc))));
    crate::coff::unwind::unwind_info(&Prologue {
        begin: 0,
        end: 0,
        len: end,
        steps,
    })
}

fn parse(data: &[u8]) -> CoffMemberObj<'_> {
    CoffMemberObj::parse(ArMember {
        name: MemberName::new("t.obj"),
        data,
    })
    .unwrap()
}

/// Each relocation of section `ordinal` of `o`: site, type and the
/// name of the symbol it reaches.
fn relocs(o: &CoffMemberObj<'_>, ordinal: u32) -> Vec<(u32, u16, String)> {
    let rows = o.symbols().unwrap();
    let name = |i| {
        let r = rows.iter().find(|r| r.index == i).unwrap();
        String::from_utf8(r.name.to_vec()).unwrap()
    };
    let raw = o.relocs(ordinal).unwrap();
    raw.iter()
        .map(|r| (r.virtual_address, r.kind, name(r.symbol_table_index)))
        .collect()
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

#[test]
fn code_matches_the_assembled_source() {
    let o = parse(CRT_OBJ);
    let text = o.payload(1).unwrap();
    let mut starts: Vec<(u64, &[u8])> = o
        .symbol_table()
        .unwrap()
        .into_iter()
        .filter_map(|s| match (s.scope, s.place) {
            (SymbolScope::Global, SymbolPlace::Section { ordinal: 1, offset }) => {
                Some((offset, s.name))
            }
            _ => None,
        })
        .collect();
    starts.sort_unstable();
    assert_eq!(starts.len(), ALL.len());
    let text_relocs = relocs(&o, 1);
    for (k, &(at, name)) in starts.iter().enumerate() {
        let end = starts.get(k + 1).map_or(text.len() as u64, |s| s.0);
        let c = ALL
            .iter()
            .find(|c| c.name.spelled().as_bytes() == name)
            .unwrap();
        assert_eq!(
            &text[at as usize..end as usize],
            c.bytes,
            "{}",
            c.name.spelled()
        );
        let want: Vec<_> = c
            .relocs
            .iter()
            .map(|&(site, t)| {
                (
                    at as u32 + site,
                    IMAGE_REL_AMD64_REL32,
                    t.spelled().to_string(),
                )
            })
            .collect();
        let got: Vec<_> = text_relocs
            .iter()
            .filter(|r| (at..end).contains(&u64::from(r.0)))
            .cloned()
            .collect();
        assert_eq!(got, want, "{}", c.name.spelled());
    }
    // one RUNTIME_FUNCTION per function with a frame, in source order
    let xdata = o.payload(4).unwrap();
    let pdata = o.payload(5).unwrap();
    let framed: Vec<_> = starts
        .iter()
        .filter_map(|&(at, n)| {
            let c = ALL
                .iter()
                .find(|c| c.name.spelled().as_bytes() == n)
                .unwrap();
            c.frame.map(|f| (at as u32, c, f))
        })
        .collect();
    assert_eq!(pdata.len(), 12 * framed.len());
    for (k, (at, c, f)) in framed.into_iter().enumerate() {
        let e = &pdata[12 * k..];
        assert_eq!(u32_at(e, 0), at, "{}", c.name.spelled());
        assert_eq!(
            u32_at(e, 4),
            at + c.bytes.len() as u32,
            "{}",
            c.name.spelled()
        );
        let x = u32_at(e, 8) as usize;
        let info = unwind_info(f.pushes, f.alloc);
        assert_eq!(xdata[x..x + info.len()], info, "{}", c.name.spelled());
    }
}

#[test]
fn each_member_defines_its_names_and_reaches_the_rest() {
    let members = members("program_main");
    let names: Vec<_> = members.iter().map(|m| m.0).collect();
    assert_eq!(
        names,
        [
            "__chkstk",
            "floor",
            "ceil",
            "trunc",
            "round",
            "strlen",
            "strncmp",
            "write",
            "exit",
            START,
            "initializers",
            "tls_start",
            "tls",
            "_fltused"
        ]
    );
    let defined = |data: &[u8]| -> Vec<String> {
        let o = parse(data);
        let syms = o.symbol_table().unwrap();
        syms.iter()
            .filter(|s| s.scope == SymbolScope::Global && s.place != SymbolPlace::Undefined)
            .map(|s| String::from_utf8(s.name.to_vec()).unwrap())
            .collect()
    };
    let exit = &members[8].1;
    assert_eq!(
        defined(exit),
        [
            "atexit",
            "exit",
            "__torajs_atexit_fns",
            "__torajs_atexit_count"
        ]
    );
    assert_eq!(
        defined(&members[10].1),
        ["__xi_a", "__xi_z", "__xc_a", "__xc_z"]
    );
    assert_eq!(defined(&members[11].1), [TLS_CALLBACKS_START]);
    assert_eq!(defined(&members[12].1), [TLS_CALLBACKS_END, "_tls_end"]);
    // the start code calls the entry it was given, and has unwind data
    let start = parse(&members[9].1);
    let calls: Vec<_> = relocs(&start, 1).into_iter().map(|r| r.2).collect();
    assert!(calls.contains(&"program_main".to_string()));
    assert!(!calls.contains(&ENTRY.spelled().to_string()));
    assert_eq!(start.payload(1).unwrap(), MAIN_CRT_STARTUP.bytes);
    assert_eq!(
        start.payload(2).unwrap(),
        unwind_info(&[3, 6, 7, 12, 13, 14, 15], 64)
    );
    let pdata = relocs(&start, 3);
    let to = |n: &str| (IMAGE_REL_AMD64_ADDR32NB, n.to_string());
    let pdata: Vec<_> = pdata.into_iter().map(|r| (r.1, r.2)).collect();
    assert_eq!(pdata, [to(START), to(START), to(".xdata")]);
    assert_eq!(
        u32_at(start.payload(3).unwrap(), 4),
        MAIN_CRT_STARTUP.bytes.len() as u32
    );
    // a leaf has no unwind data
    assert_eq!(parse(&members[0].1).sections().len(), 1);
}
