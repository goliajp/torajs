//! Read ELF runtime archives through the linker's ELF reader and count
//! what they hold: one row per archive (members, most sections in one
//! member, defined global / local and undefined symbols, relocations),
//! then relocations by type over all of them.
//!
//! Usage: `probe_elf_census <libtorajs_*.a>...`. Exits 1 when no path
//! is given or any archive fails to read.

use std::collections::BTreeMap;
use std::process::ExitCode;

use torajs_elf::{aarch64_reloc_name, tls_model};
use torajs_link::elf::read::census::census;

fn main() -> ExitCode {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: probe_elf_census <archive.a>...");
        return ExitCode::FAILURE;
    }
    let mut total: BTreeMap<u32, usize> = BTreeMap::new();
    let (mut members, mut failed) = (0, 0);
    println!("archive\tmembers\tmax_sections\tdefined_global\tdefined_local\tundefined\trelocs");
    for path in &paths {
        let name = path.rsplit('/').next().unwrap_or(path);
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                println!("{name}\tREAD ERROR {e}");
                failed += 1;
                continue;
            }
        };
        match census(&bytes) {
            Ok(c) => {
                members += c.members;
                let n: usize = c.relocs.values().sum();
                println!(
                    "{name}\t{}\t{}\t{}\t{}\t{}\t{n}",
                    c.members, c.max_sections, c.defined_globals, c.defined_locals, c.undefined
                );
                for (t, k) in c.relocs {
                    *total.entry(t).or_default() += k;
                }
            }
            Err(e) => {
                println!("{name}\tERROR {e:?}");
                failed += 1;
            }
        }
    }
    println!("\nr_type\tname\ttls_model\tcount");
    for (t, k) in &total {
        let name = aarch64_reloc_name(*t).unwrap_or("?");
        let model = tls_model(*t).map_or("-".to_string(), |m| format!("{m:?}"));
        println!("{t}\t{name}\t{model}\t{k}");
    }
    println!(
        "\narchives {} read {} failed {failed} members {members} relocs {}",
        paths.len(),
        paths.len() - failed,
        total.values().sum::<usize>()
    );
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
