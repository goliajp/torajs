//! The DLL exporting each Windows API function a member reaches through
//! an `__imp_` name that no input defines.
//!
//! Rust's standard library names the DLL of every function it binds
//! (its `link!` lines and `raw-dylib` blocks), but without `raw-dylib`
//! it links them all through `kernel32.lib` and adds the other import
//! libraries by name only, so its objects keep the `__imp_` names and
//! nothing else: which DLL each one lives in is gone by the time the
//! link reads them. `dlls.txt` puts it back, one `<dll> <name>` line per
//! function, for every function the standard library (with the
//! backtrace crate it compiles in) of the pinned toolchain and of the
//! newest nightly binds, and every one the runtime binds itself;
//! `dlls.py` writes it from those sources. The table is closed: a name
//! it does not list stays unresolved and the link fails naming it,
//! rather than guessing a DLL the loader would refuse.

const TABLE: &str = include_str!("dlls.txt");

/// The DLL exporting function `name`, if the table lists it.
pub(crate) fn dll_of(name: &[u8]) -> Option<&'static str> {
    TABLE.lines().find_map(|line| {
        let (dll, f) = line.split_once(' ')?;
        (f.as_bytes() == name).then_some(dll)
    })
}

/// Every `(dll, name)` row of the table.
#[cfg(test)]
pub(crate) fn rows() -> impl Iterator<Item = (&'static str, &'static str)> {
    TABLE
        .lines()
        .map(|l| l.split_once(' ').expect("a `<dll> <name>` line"))
}
