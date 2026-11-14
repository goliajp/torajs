//! Comparing one function's two compilations.

use super::Norm;

/// The first byte offset where the two functions part: in the code, or
/// at a relocation that differs.
pub(super) fn first_difference(a: (&[u8], &[Norm]), b: (&[u8], &[Norm])) -> Option<usize> {
    let code = (a.0.iter().zip(b.0).position(|(x, y)| x != y))
        .or_else(|| (a.0.len() != b.0.len()).then(|| a.0.len().min(b.0.len())));
    let mut ra = a.1.to_vec();
    let mut rb = b.1.to_vec();
    ra.sort();
    rb.sort();
    let reloc = (ra.iter().zip(&rb).find(|(x, y)| x != y))
        .map(|(x, y)| x.0.min(y.0) as usize)
        .or_else(|| {
            let longer = if ra.len() > rb.len() { &ra } else { &rb };
            longer.get(ra.len().min(rb.len())).map(|r| r.0 as usize)
        });
    match (code, reloc) {
        (Some(c), Some(r)) => Some(c.min(r)),
        (c, r) => c.or(r),
    }
}

/// Under `TORAJS_UNIT_DIFF_DUMP=<dir>`, write each side of a function
/// that differs into `<dir>/<name>.{prog,unit}`: its code as hex words
/// (what `llvm-mc --disassemble` reads), then its relocations as `#`
/// comments.
pub(super) fn dump(name: &str, prog: (&[u8], &[Norm]), unit: (&[u8], &[Norm])) {
    let Some(dir) = std::env::var_os("TORAJS_UNIT_DIFF_DUMP") else {
        return;
    };
    for (side, (code, relocs)) in [("prog", prog), ("unit", unit)] {
        let mut text = String::new();
        for (i, w) in code.chunks(4).enumerate() {
            let hex: Vec<String> = w.iter().map(|b| format!("{b:#04x}")).collect();
            text.push_str(&format!("{} # {:#x}\n", hex.join(" "), i * 4));
        }
        let mut relocs = relocs.to_vec();
        relocs.sort();
        for (at, kind, target) in relocs {
            text.push_str(&format!("# reloc {at:#x} {kind} {target}\n"));
        }
        let path = std::path::Path::new(&dir).join(format!("{name}.{side}"));
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("error: cannot write `{}`: {e}", path.display());
        }
    }
}
