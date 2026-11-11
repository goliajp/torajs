//! The fixture in `testdata/` (two objects clang wrote for
//! x86_64-pc-windows-msvc and a kernel32 import library from
//! llvm-dlltool; `gen.sh` rebuilds them) linked, and every relocation
//! site of the reached code read back. The sites are llvm-readobj's
//! reading of the objects.

use super::patch::{Addr, Addrs, apply};
use super::pool::Pool;
use super::*;
use crate::coff::write::layout::IMAGE_BASE;
use crate::member_record::{RelocKind, RelocRecord, RelocTarget};

const A: &[u8] = include_bytes!("testdata/pe_link_a.obj");
const B: &[u8] = include_bytes!("testdata/pe_link_b.obj");
const KERNEL32: &[u8] = include_bytes!("testdata/kernel32.lib");

fn input(objects: &[&'static [u8]]) -> PeLinkInput<'static> {
    PeLinkInput {
        objects: objects.iter().map(|&o| ("o.obj", o)).collect(),
        libs: PeLibs::Archives(vec![KERNEL32]),
        entry: "start",
        crt_start: false,
    }
}

/// The fixture linked, with the address each name resolves to.
struct Linked {
    out: PeLinked,
    vas: Vec<(&'static str, u64)>,
}

const NAMES: [&str; 9] = [
    "start",
    "bump",
    "twice",
    "from_b",
    "table",
    "overridden",
    "fallback",
    ".refptr.absent",
    "absent",
];

fn link() -> Linked {
    let input = input(&[A, B]);
    let out = link_pe(&input).unwrap();
    let crt = crate::coff::crt::members(input.entry);
    let crt: Vec<(&str, &[u8])> = crt.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    let pool = Pool::read(&input, &crt).unwrap();
    let live = reach::reach(&pool, "start").unwrap();
    let placed = place::place(&pool, &live).unwrap();
    assert_eq!(placed.shape, out.layout.shape);
    let addrs = Addrs::new(&placed, &out.layout, &live);
    let vas = NAMES
        .iter()
        .map(|&n| match pool.by_name(n.as_bytes(), None).unwrap() {
            // `absent` is a weak reference only `a` makes
            None => (n, u64::MAX),
            Some(loc) => (n, addrs.of(loc).unwrap().va),
        })
        .collect();
    Linked { out, vas }
}

impl Linked {
    fn va(&self, name: &str) -> u64 {
        self.vas.iter().find(|v| v.0 == name).unwrap().1
    }

    fn bytes(&self, va: u64, len: usize) -> &[u8] {
        let l = &self.out.layout;
        let i = (0..self.out.sections.len())
            .rev()
            .find(|&i| l.section_va(i).unwrap() <= va)
            .unwrap();
        &self.out.sections[i][(va - l.section_va(i).unwrap()) as usize..][..len]
    }

    fn u32_at(&self, va: u64) -> u32 {
        u32::from_le_bytes(self.bytes(va, 4).try_into().unwrap())
    }

    fn u64_at(&self, va: u64) -> u64 {
        u64::from_le_bytes(self.bytes(va, 8).try_into().unwrap())
    }

    /// Where the rel32 field at `site` of function `f` points.
    fn rel32(&self, f: &str, site: u64) -> u64 {
        let p = self.va(f) + site;
        p.wrapping_add(4)
            .wrapping_add(self.u32_at(p) as i32 as i64 as u64)
    }

    fn iat_slot(&self, function: &str) -> u64 {
        let imports = &self.out.layout.shape.imports;
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].dll, "kernel32.dll");
        let s = imports[0]
            .symbols
            .iter()
            .position(|s| s == function)
            .unwrap();
        self.out.layout.iat_slot_va(0, s).unwrap()
    }
}

#[test]
fn calls_reach_their_definitions_stubs_and_iat_slots() {
    let l = link();
    assert_eq!(l.out.entry_va, l.va("start"));
    assert_eq!(l.rel32("start", 0x8), l.va("bump"));
    assert_eq!(l.rel32("start", 0xf), l.va("twice"));
    assert_eq!(l.rel32("start", 0x1b), l.va("from_b"));
    assert_eq!(l.rel32("start", 0x25), l.va("table"));
    assert_eq!(l.rel32("start", 0x2f), l.va("table") + 8);
    let stub = l.rel32("start", 0x36);
    assert_eq!(l.bytes(stub, 2), [0xff, 0x25]);
    assert_eq!(
        stub.wrapping_add(6)
            .wrapping_add(l.u32_at(stub + 2) as i32 as u64),
        l.iat_slot("GetTickCount")
    );
    assert_eq!(l.rel32("start", 0x5e), l.iat_slot("ExitProcess"));
    assert_eq!(l.rel32("from_b", 0x5), l.va("twice"));
    // GetStdHandle is in the library but never referenced
    assert_eq!(
        l.out.layout.shape.imports[0].symbols,
        ["GetTickCount", "ExitProcess"]
    );
}

#[test]
fn weak_externals_take_the_strong_definition_or_their_default() {
    let l = link();
    // `b`'s strong `overridden` returns 10, `a`'s weak default 1
    assert_eq!(l.u64_at(l.va("table")), l.va("overridden"));
    assert_eq!(l.bytes(l.va("overridden"), 2), [0xb8, 10]);
    assert_eq!(l.u64_at(l.va("table") + 8), l.va("fallback"));
    assert_eq!(l.bytes(l.va("fallback"), 2), [0xb8, 2]);
    // nothing defines `absent`: the pointer `if (absent)` reads is 0
    // `cmpq $0, .refptr.absent(%rip)`: an imm8 follows the field
    assert_eq!(l.rel32("start", 0x43) + 1, l.va(".refptr.absent"));
    assert_eq!(l.rel32("start", 0x4c), l.va(".refptr.absent"));
    assert_eq!(l.u64_at(l.va(".refptr.absent")), 0);
}

#[test]
fn thread_locals_read_the_index_slot_and_their_template_offset() {
    let l = link();
    let tls_index = l.out.layout.tls_index_va().unwrap();
    assert_eq!(l.rel32("bump", 0x2), tls_index);
    assert_eq!(l.rel32("from_b", 0xb), tls_index);
    // `tls_counter` opens the template, `tls_b` follows it
    assert_eq!(l.u32_at(l.va("bump") + 0x15), 0);
    assert_eq!(l.u32_at(l.va("bump") + 0x1d), 0);
    assert_eq!(l.u32_at(l.va("from_b") + 0x1e), 4);
    let tls = l.out.layout.shape.tls.unwrap();
    // the synthesized `.tls$ZZZ` byte ends it
    assert_eq!(l.out.sections[tls.section], [7, 0, 0, 0, 5, 0, 0, 0, 0]);
}

#[test]
fn one_copy_of_an_any_comdat_is_kept() {
    let l = link();
    // `lea eax, [rcx + rcx]; ret`, the body of `twice`
    let text = &l.out.sections[0];
    let copies = text
        .windows(4)
        .filter(|w| *w == [0x8d, 0x04, 0x09, 0xc3])
        .count();
    assert_eq!(copies, 1);
}

#[test]
fn pdata_entries_cover_the_reached_functions_in_address_order() {
    let l = link();
    let p = l.out.layout.shape.exception.unwrap();
    let pdata = &l.out.sections[p];
    let begins: Vec<u64> = pdata
        .as_chunks::<12>()
        .0
        .iter()
        .map(|e| IMAGE_BASE + u64::from(u32::from_le_bytes(e[..4].try_into().unwrap())))
        .collect();
    let mut want = vec![l.va("start"), l.va("from_b")];
    want.sort_unstable();
    assert_eq!(begins, want);
    let exe = l.out.write().unwrap();
    // set to read the image back with llvm-readobj / llvm-objdump
    if let Some(path) = std::env::var_os("TORAJS_PE_LINK_OUT") {
        std::fs::write(path, exe).unwrap();
    }
}

#[test]
fn each_64_bit_address_but_an_absolute_one_is_a_base_relocation_site() {
    let l = link();
    let rva = |name| (l.va(name) - IMAGE_BASE) as u32;
    let mut sites = l.out.base_relocs.clone();
    sites.sort_unstable();
    // `table`'s two pointers; `.refptr.absent` holds absolute 0
    assert_eq!(sites, [rva("table"), rva("table") + 8]);
    assert!(l.out.layout.shape.base_relocs);
}

#[test]
fn unresolved_names_are_listed_sorted() {
    let Err(PeLinkError::Unresolved(names)) = link_pe(&input(&[A])) else {
        panic!("`a` alone linked");
    };
    assert_eq!(names, ["from_b"]);
}

#[test]
fn a_noduplicates_comdat_twice_is_refused() {
    let err = link_pe(&input(&[A, A, B])).unwrap_err();
    assert!(
        matches!(err, PeLinkError::DuplicateComdat { selection: 1, .. }),
        "{err:?}"
    );
}

#[test]
fn absolute_fields_out_of_range_are_errors_and_section_indexes_count_from_one() {
    let input = input(&[A, B]);
    let out = link_pe(&input).unwrap();
    let reloc = |kind| RelocRecord {
        site: 0,
        target: RelocTarget::Symbol(0),
        kind,
        addend: 0,
    };
    let mut field = [0u8; 8];
    let at = |section| Addr {
        va: IMAGE_BASE + 0x1000,
        section,
    };
    let err = apply(
        &mut field,
        0,
        &reloc(RelocKind::Abs32),
        at(None),
        &out.layout,
    );
    assert!(matches!(err, Err(PeLinkError::RelocOverflow { .. })));
    apply(
        &mut field,
        0,
        &reloc(RelocKind::SectionIndex16),
        at(Some(2)),
        &out.layout,
    )
    .unwrap();
    assert_eq!(field[..2], [3, 0]);
    apply(
        &mut field,
        0,
        &reloc(RelocKind::ImageRel32),
        at(None),
        &out.layout,
    )
    .unwrap();
    assert_eq!(field[..4], 0x1000u32.to_le_bytes());
    let err = apply(
        &mut field,
        0,
        &reloc(RelocKind::SecRel32),
        at(None),
        &out.layout,
    );
    assert!(matches!(err, Err(PeLinkError::NoSection { .. })));
}

/// The runtime archives of an x86_64-pc-windows-msvc build linked from
/// a root object (`TORAJS_PE_LINK_ROOT`, entered at `start`) against
/// every `.lib` in `TORAJS_PE_LINK_LIBS`: the link supplies every C
/// library function and import they need, so all that stays undefined
/// is the tables a program's own build emits.
#[test]
#[ignore = "needs the runtime archives of a Windows build"]
fn runtime_archives_leave_only_the_programs_tables_undefined() {
    let var = |v| std::env::var_os(v).expect(v);
    let root = std::fs::read(var("TORAJS_PE_LINK_ROOT")).unwrap();
    let mut libs: Vec<_> = std::fs::read_dir(var("TORAJS_PE_LINK_LIBS"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "lib"))
        .collect();
    libs.sort();
    let bytes: Vec<Vec<u8>> = libs.iter().map(|p| std::fs::read(p).unwrap()).collect();
    let input = PeLinkInput {
        objects: vec![("root.obj", &root)],
        libs: PeLibs::Archives(bytes.iter().map(Vec::as_slice).collect()),
        entry: "start",
        crt_start: false,
    };
    match link_pe(&input) {
        Ok(out) => println!("linked: {} sections", out.sections.len()),
        Err(PeLinkError::Unresolved(names)) => {
            println!("{} undefined:", names.len());
            for n in &names {
                println!("  {n}");
            }
            assert!(names.iter().all(|n| n.starts_with("__torajs_")));
        }
        Err(e) => panic!("{e:?}"),
    }
}
