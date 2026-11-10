//! A C program (`../crt/testdata/pe_crt.c`) linked against nothing but
//! what the link synthesizes: the start code, the C library pieces it
//! calls, `__chkstk`, `_fltused` and kernel32's imports, read back
//! from the image.

use super::patch::Addrs;
use super::pool::Pool;
use super::*;
use crate::coff::write::layout::IMAGE_BASE;

const PROGRAM: &[u8] = include_bytes!("../crt/testdata/pe_crt.obj");

struct Linked {
    out: PeLinked,
    vas: Vec<(&'static str, u64)>,
}

const NAMES: [&str; 17] = [
    "mainCRTStartup",
    "main",
    "write",
    "exit",
    "atexit",
    "ceil",
    "round",
    "__chkstk",
    "__xi_a",
    "__xi_z",
    "__xc_a",
    "__xc_z",
    "tls_callback",
    "initializer",
    "constructor",
    "__torajs_atexit_count",
    "__torajs_atexit_fns",
];

fn link() -> Linked {
    let input = PeLinkInput {
        objects: vec![("pe_crt.obj", PROGRAM)],
        libs: Vec::new(),
        entry: "main",
        crt_start: true,
    };
    let out = link_pe(&input).unwrap();
    let crt = crt::members(input.entry);
    let crt: Vec<(&str, &[u8])> = crt.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    let pool = Pool::read(&input, &crt).unwrap();
    let live = reach::reach(&pool, crt::START).unwrap();
    let placed = place::place(&pool, &live).unwrap();
    assert_eq!(placed.shape, out.layout.shape);
    let addrs = Addrs::new(&placed, &out.layout, &live);
    // the program names `_fltused` without a relocation to it: defined,
    // so the object links as MSVC's would, but not reached
    let fltused = pool.by_name(b"_fltused", None).unwrap();
    assert!(matches!(fltused, Some(resolve::Loc::Section { .. })));
    let vas = NAMES
        .iter()
        .map(|&n| {
            let loc = pool.by_name(n.as_bytes(), None).unwrap().unwrap();
            (n, addrs.of(loc).unwrap().va)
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

    fn u64_at(&self, va: u64) -> u64 {
        u64::from_le_bytes(self.bytes(va, 8).try_into().unwrap())
    }

    /// Where the rel32 field at `va` points.
    fn rel32(&self, va: u64) -> u64 {
        let d = i32::from_le_bytes(self.bytes(va, 4).try_into().unwrap());
        (va + 4).wrapping_add(d as i64 as u64)
    }

    fn iat_slot(&self, function: &str) -> u64 {
        let imports = &self.out.layout.shape.imports;
        let s = imports[0].symbols.iter().position(|s| s == function);
        self.out.layout.iat_slot_va(0, s.unwrap()).unwrap()
    }

    /// Synthesized function `name` is in the image with its bytes, each
    /// rel32 field reaching `target(name of the field's target)`.
    fn has_code(&self, name: &str, target: impl Fn(&str) -> u64) {
        let (bytes, relocs) = crt::code_of(name);
        let at = self.va(name);
        let mut image = self.bytes(at, bytes.len()).to_vec();
        for &(site, t) in relocs {
            assert_eq!(self.rel32(at + u64::from(site)), target(t), "{name} -> {t}");
            image[site as usize..site as usize + 4].fill(0);
        }
        assert_eq!(image, bytes, "{name}");
    }
}

#[test]
fn the_start_code_is_the_entry_and_reaches_main_exit_and_kernel32() {
    let l = link();
    assert_eq!(l.out.entry_va, l.va("mainCRTStartup"));
    let imports = &l.out.layout.shape.imports;
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].dll, "kernel32.dll");
    let mut got = imports[0].symbols.clone();
    got.sort_unstable();
    let want = [
        "ExitProcess",
        "GetCommandLineW",
        "GetEnvironmentStringsW",
        "GetProcessHeap",
        "GetStdHandle",
        "HeapAlloc",
        "WideCharToMultiByte",
        "WriteFile",
    ];
    assert_eq!(got, want);
    let target = |t: &str| match t.strip_prefix("__imp_") {
        Some(f) => l.iat_slot(f),
        None => l.va(t),
    };
    for f in ["mainCRTStartup", "write", "exit", "atexit", "ceil", "round"] {
        l.has_code(f, target);
    }
    l.has_code("__chkstk", target);
}

#[test]
fn initializer_and_constructor_lists_sit_between_their_brackets() {
    let l = link();
    let (xi_a, xi_z) = (l.va("__xi_a"), l.va("__xi_z"));
    let (xc_a, xc_z) = (l.va("__xc_a"), l.va("__xc_z"));
    assert!(xi_a < l.va("initializer") && l.va("initializer") < xi_z);
    assert!(xc_a < l.va("constructor") && l.va("constructor") < xc_z);
    for bracket in [xi_a, xi_z, xc_a, xc_z] {
        assert_eq!(l.u64_at(bracket), 0);
    }
    // the pointers hold code addresses, and are base relocation sites
    let text = l.out.layout.section_va(0).unwrap();
    let rva = |va: u64| (va - IMAGE_BASE) as u32;
    for p in ["initializer", "constructor", "tls_callback"] {
        let f = l.u64_at(l.va(p));
        let len = l.out.sections[0].len() as u64;
        assert!((text..text + len).contains(&f), "{p}");
        assert!(l.out.base_relocs.contains(&rva(l.va(p))), "{p}");
    }
}
