//! Reading the COFF objects rustc writes into the runtime archives of
//! an MSVC target: the `.lib` container with its linker members, long
//! names and short import members; each object's sections, symbol
//! table with its auxiliary records, string table and x64
//! relocations; COMDAT selection and weak externals; and the `$`
//! grouping that merges `.CRT$XCU` into `.CRT` and `.tls$` into
//! `.tls` in name order. `.pdata` / `.xdata` read as ordinary
//! read-only sections.
//!
//! Nothing in `tr` calls this module yet, so no `tr` links it.

pub mod archive;
pub mod comdat;
pub mod group;
pub mod image;
pub mod import;
pub mod object;
pub(crate) mod records;

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_fixture;
#[cfg(test)]
mod tests_names;
