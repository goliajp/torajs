//! The back half of `tr build` and `tr run`: from the program's SSA to
//! the machine code and the rows the link lays out.

pub mod compile;
mod extern_relocs;
pub mod glue;
mod glue_win64;
mod glue_x86;
pub mod regex_entries;
pub mod reject_stub;
pub mod synthesize;
pub mod units;
