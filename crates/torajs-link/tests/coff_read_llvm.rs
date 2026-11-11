//! A real MSVC runtime archive read by the COFF reader and by LLVM's
//! tools, member by member: section count, symbol table rows, every
//! relocation (section, offset, type, symbol), the undefined externals
//! and each short import's symbols must agree. `TORAJS_COFF_LIB` names
//! the `.lib` (one a release build with
//! `TORAJS_EXTRA_TARGETS=x86_64-pc-windows-msvc` writes) and
//! `TORAJS_LLVM_BIN` the directory holding `llvm-readobj` and
//! `llvm-nm`, so the test is ignored by default:
//!
//! ```text
//! TORAJS_COFF_LIB=target/x86_64-pc-windows-msvc/release/torajs_syscall.lib \
//! TORAJS_LLVM_BIN=/opt/homebrew/opt/llvm/bin \
//!   cargo nextest run -p torajs-link --test coff_read_llvm --run-ignored all
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::Command;

use torajs_link::coff::read::archive::{CoffArMember, parse_coff_archive};
use torajs_link::coff::read::object::CoffMemberObj;
use torajs_link::member_record::{MemberObject, SymbolPlace, SymbolScope};
use torajs_pe::amd64_reloc_name;

/// One member as either side reads it.
#[derive(Debug, Default, PartialEq, Eq)]
struct Reading {
    import_symbols: Vec<String>,
    sections: usize,
    symbol_rows: usize,
    /// (section, offset, type, symbol index)
    relocs: Vec<(u32, u32, String, u32)>,
}

fn tool(name: &str, args: &[&str]) -> String {
    let bin = PathBuf::from(std::env::var_os("TORAJS_LLVM_BIN").expect("TORAJS_LLVM_BIN is set"));
    let out = Command::new(bin.join(name)).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn field<T: std::str::FromStr>(line: &str, key: &str) -> Option<T> {
    line.trim().strip_prefix(key)?.trim().parse().ok()
}

/// `llvm-readobj --file-headers --relocations`, one reading per member.
fn readobj(lib: &str) -> Vec<Reading> {
    let text = tool("llvm-readobj", &["--file-headers", "--relocations", lib]);
    let mut out: Vec<Reading> = Vec::new();
    let mut section = 0u32;
    for line in text.lines() {
        if line.starts_with("File: ") {
            out.push(Reading::default());
            continue;
        }
        let Some(r) = out.last_mut() else { continue };
        if let Some(s) = line.strip_prefix("Symbol: ") {
            r.import_symbols.push(s.to_owned());
        } else if let Some(n) = field(line, "SectionCount:") {
            r.sections = n;
        } else if let Some(n) = field(line, "SymbolCount:") {
            r.symbol_rows = n;
        } else if let Some(rest) = line.strip_prefix("  Section (") {
            section = rest.split(')').next().unwrap().parse().unwrap();
        } else if let Some(row) = line.strip_prefix("    0x") {
            let w: Vec<&str> = row.split_whitespace().collect();
            let offset = u32::from_str_radix(w[0], 16).unwrap();
            let index = w[w.len() - 1].trim_matches(['(', ')']).parse().unwrap();
            r.relocs.push((section, offset, w[1].to_owned(), index));
        }
    }
    out
}

/// `llvm-nm -u -A`: the undefined names of each member name.
fn nm_undefined(lib: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for line in tool("llvm-nm", &["-u", "-A", lib]).lines() {
        let rest = line.strip_prefix(lib).unwrap().strip_prefix(':').unwrap();
        let (member, sym) = rest.split_once(": ").unwrap();
        let sym = sym.trim().strip_prefix("U ").unwrap();
        out.entry(member.to_owned())
            .or_default()
            .insert(sym.to_owned());
    }
    out
}

fn object_reading(obj: &CoffMemberObj<'_>) -> Reading {
    let rows = obj.symbols().unwrap();
    let mut relocs = Vec::new();
    for s in obj.sections() {
        // every type a rustc object carries maps to a neutral kind
        obj.reloc_records(s.ordinal).unwrap();
        for r in obj.relocs(s.ordinal).unwrap() {
            let ty = amd64_reloc_name(r.kind).unwrap().to_owned();
            relocs.push((s.ordinal, r.virtual_address, ty, r.symbol_table_index));
        }
    }
    Reading {
        import_symbols: Vec::new(),
        sections: obj.sections().len(),
        symbol_rows: rows.iter().map(|r| 1 + r.aux.len() / 18).sum(),
        relocs,
    }
}

#[test]
#[ignore = "needs TORAJS_COFF_LIB and TORAJS_LLVM_BIN"]
fn a_runtime_lib_reads_as_llvm_reads_it() {
    let lib = std::env::var("TORAJS_COFF_LIB").expect("TORAJS_COFF_LIB is set");
    let bytes = std::fs::read(&lib).unwrap();
    let ar = parse_coff_archive(&bytes).unwrap();
    let mut ours = Vec::new();
    let mut undefined: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for m in &ar.members {
        match m {
            CoffArMember::Import { import, .. } => ours.push(Reading {
                import_symbols: import
                    .defined_symbols()
                    .iter()
                    .map(|s| String::from_utf8(s.clone()).unwrap())
                    .collect(),
                ..Reading::default()
            }),
            CoffArMember::Object(member) => {
                let obj = CoffMemberObj::parse(*member).unwrap();
                ours.push(object_reading(&obj));
                let names = obj.symbol_records().unwrap().into_iter().filter(|s| {
                    s.scope == SymbolScope::Global && s.place == SymbolPlace::Undefined
                });
                let set = undefined.entry(member.name.to_string()).or_default();
                set.extend(names.map(|s| String::from_utf8(s.name.to_vec()).unwrap()));
            }
        }
    }
    undefined.retain(|_, s| !s.is_empty());
    let theirs = readobj(&lib);
    assert_eq!(ours.len(), theirs.len(), "member count");
    for (i, (a, b)) in ours.iter().zip(&theirs).enumerate() {
        assert_eq!(a, b, "member {i}");
    }
    assert_eq!(undefined, nm_undefined(&lib));
    let relocs: usize = ours.iter().map(|r| r.relocs.len()).sum();
    let rows: usize = ours.iter().map(|r| r.symbol_rows).sum();
    let undef: usize = undefined.values().map(BTreeSet::len).sum();
    eprintln!(
        "{} members, {} index entries, {rows} symbol rows, {relocs} relocations, {undef} undefined names: all equal",
        ours.len(),
        ar.index.len()
    );
}
