//! What a PE link supplies itself instead of a C runtime and import
//! libraries: the start code ([`START`]: the command line and the
//! environment as UTF-8 `argv` / `envp`, the `.CRT$XI*` initializers
//! and `.CRT$XC*` constructors, the entry, `exit`), the few C library
//! functions the runtime calls (`write`, `exit` / `atexit`, `strlen`,
//! `strncmp`, `floor` / `ceil` / `trunc` / `round`), `__chkstk`,
//! `_fltused`, the brackets around the initializer and TLS callback
//! lists, and (through [`dll_of`]) the import of each `__imp_` name
//! nothing else defines.
//!
//! Each piece is a small COFF object offered after the last `.lib`: a
//! definition from any input wins over it, and a member is linked only
//! when a reference reaches it, so a program pays for the pieces it
//! uses and nothing else. Building them is a few hundred bytes of
//! copying per PE link; other targets never call this.

mod code;
mod dlls;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_dlls;
#[cfg(test)]
mod tests_tls;

use torajs_pe::{
    IMAGE_REL_AMD64_REL32, IMAGE_SCN_CNT_CODE, IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_READ,
};

use torajs_codegen::unwind::{Prologue, Step};

use crate::coff::unwind::FunctionTable;
use crate::coff::write::object::{DATA, Object, RDATA, Target};
use code::{Code, ENTRY, Frame};
pub(crate) use dlls::dll_of;

/// The symbol the image starts at when the link supplies the start code.
pub(crate) const START: &str = code::MAIN_CRT_STARTUP.name;
/// The null in `.CRT$XLA` that opens the TLS callback list, linked
/// whenever the image has a TLS directory; the directory points 8 bytes
/// past it. A member of its own, so an input that defines it (as the
/// MSVC runtime's `tlssup.obj` does) leaves no second null after it.
pub(crate) const TLS_CALLBACKS_START: &str = "__xl_a";
/// The null that ends the TLS callback list, linked whenever the image
/// has a TLS directory.
pub(crate) const TLS_CALLBACKS_END: &str = "__xl_z";
/// Whether an input section named `name` holds TLS callbacks: the
/// `.CRT$XLA` .. `.CRT$XLZ` list the TLS directory points at.
pub(crate) fn is_tls_callback_list(name: &[u8]) -> bool {
    name.starts_with(b".CRT$XL")
}

/// The `atexit` table's size: the 32 functions C guarantees.
const ATEXIT_SLOTS: u32 = 32;

const TEXT: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ;

/// Every synthesized member, named, `entry` the function the start
/// code calls.
pub(crate) fn members(entry: &str) -> Vec<(&'static str, Vec<u8>)> {
    use code::*;
    let mut out: Vec<(&'static str, Vec<u8>)> =
        [CHKSTK, FLOOR, CEIL, TRUNC, ROUND, STRLEN, STRNCMP, WRITE]
            .iter()
            .map(|c| (c.name, text(&[*c], entry).bytes()))
            .collect();
    let mut exit = text(&[ATEXIT, EXIT], entry);
    let table = exit.bss(".bss", 8, 8 * ATEXIT_SLOTS + 4);
    exit.define("__torajs_atexit_fns", table, 0, true, false);
    exit.define(
        "__torajs_atexit_count",
        table,
        8 * ATEXIT_SLOTS,
        true,
        false,
    );
    out.push(("exit", exit.bytes()));
    out.push((START, text(&[MAIN_CRT_STARTUP], entry).bytes()));
    let mut init = Object::default();
    for (section, name) in [
        (".CRT$XIA", "__xi_a"),
        (".CRT$XIZ", "__xi_z"),
        (".CRT$XCA", "__xc_a"),
        (".CRT$XCZ", "__xc_z"),
    ] {
        let s = init.section(section, RDATA, 8, vec![0; 8]);
        init.define(name, s, 0, true, false);
    }
    out.push(("initializers", init.bytes()));
    let mut start = Object::default();
    let s = start.section(".CRT$XLA", RDATA, 8, vec![0; 8]);
    start.define(TLS_CALLBACKS_START, s, 0, true, false);
    out.push(("tls_start", start.bytes()));
    let mut tls = Object::default();
    let end = tls.section(".CRT$XLZ", RDATA, 8, vec![0; 8]);
    tls.define(TLS_CALLBACKS_END, end, 0, true, false);
    // a template to point the directory at when no input has one
    let template = tls.section(".tls$ZZZ", DATA, 1, vec![0]);
    tls.define("_tls_end", template, 0, true, false);
    out.push(("tls", tls.bytes()));
    let mut fltused = Object::default();
    // the value the MSVC runtime gives it; only the definition matters
    let s = fltused.section(".rdata", RDATA, 4, 0x9875u32.to_le_bytes().to_vec());
    fltused.define("_fltused", s, 0, true, false);
    out.push(("_fltused", fltused.bytes()));
    out
}

/// Synthesized function `name`'s bytes and rel32 fields.
#[cfg(test)]
pub(crate) fn code_of(name: &str) -> (&'static [u8], &'static [(u32, &'static str)]) {
    use code::*;
    let all = [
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
    let c = all
        .iter()
        .find(|c| c.name == name)
        .expect("a synthesized function");
    (c.bytes, c.relocs)
}

/// One `.text` holding `codes`, each 16-byte aligned, with their
/// relocations and unwind data.
fn text(codes: &[Code], entry: &str) -> Object {
    let mut o = Object::default();
    let mut bytes = Vec::new();
    let mut at = Vec::new();
    for c in codes {
        bytes.resize(bytes.len().next_multiple_of(16), 0xcc);
        at.push(bytes.len() as u32);
        bytes.extend_from_slice(c.bytes);
    }
    let s = o.section(".text", TEXT, 16, bytes);
    for (c, &base) in codes.iter().zip(&at) {
        o.define(c.name, s, base, true, true);
        for &(site, target) in c.relocs {
            let target = if target == ENTRY { entry } else { target };
            o.reloc(
                s,
                base + site,
                IMAGE_REL_AMD64_REL32,
                Target::Name(target.to_string()),
            );
        }
    }
    for c in codes {
        if let Some(f) = c.frame {
            unwind(&mut o, c.name, c.bytes.len() as u32, f);
        }
    }
    o
}

/// The `RUNTIME_FUNCTION` and `UNWIND_INFO` of function `func`, defined
/// in `o` and `len` bytes long, whose prologue is `frame`.
fn unwind(o: &mut Object, func: &str, len: u32, frame: Frame) {
    let mut steps = Vec::new();
    let mut end = 0u32;
    for &reg in frame.pushes {
        // `push r8`..`push r15` take a REX prefix
        end += if reg < 8 { 1 } else { 2 };
        steps.push((end, Step::Push(reg)));
    }
    // `sub rsp, imm8`
    end += 4;
    steps.push((end, Step::Alloc(u32::from(frame.alloc))));
    let p = Prologue {
        begin: 0,
        end: len,
        len: end,
        steps,
    };
    let mut t = FunctionTable::default();
    t.add(func, &[p]);
    o.function_table(t);
}
