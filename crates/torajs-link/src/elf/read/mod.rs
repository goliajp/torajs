//! Reading the ELF member objects rustc writes into the runtime
//! archives of an ELF target: the GNU archive container, each member's
//! sections, symbol table and `SHT_RELA` relocations.

pub mod archive;
pub mod census;
mod gotpcrelx;
pub mod image;
pub mod member_obj;
mod member_records;

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_x86;
