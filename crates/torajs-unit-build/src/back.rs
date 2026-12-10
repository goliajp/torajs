//! The back half of `tr build` and `tr run`: from the program's SSA to
//! the machine code and the rows the link lays out.

#[cfg(test)]
mod class_names_tests;
pub mod compile;
#[cfg(test)]
mod data_ids_tests;
mod extern_relocs;
pub mod glue;
mod glue_win64;
mod glue_x86;
pub mod link_config;
pub mod prune;
mod reach_why;
pub mod regex_entries;
pub mod reject_stub;
pub mod synthesize;
pub mod tables;
mod twin_rows;
mod twin_rows_judge;
#[cfg(test)]
mod twin_rows_tests;
pub mod units;
pub mod value_escape;
mod value_escape_slots;
#[cfg(test)]
mod value_escape_tests;
