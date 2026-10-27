//! Reading the ELF member objects rustc writes into the runtime
//! archives of an ELF target: the GNU archive container, each member's
//! sections, symbol table and `SHT_RELA` relocations.

pub mod archive;
pub mod census;
pub mod member_obj;

#[cfg(test)]
mod tests;
