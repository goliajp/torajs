//! Writing a PE32+ executable for x64 Windows from sections already
//! laid out: [`layout`] fixes every address from the sections' sizes,
//! the imports and the TLS template, and [`image`] writes the headers,
//! the section bytes and the tables the link synthesizes (import
//! directory with its lookup and address tables, TLS directory with
//! its index slot and callback array, and the base relocations
//! that let the loader map the image anywhere). [`object`] writes the
//! COFF relocatable objects the link synthesizes, among them
//! [`program`], the program's own.
//!
//! Nothing in `tr` calls this module yet, so no `tr` links it.

mod basereloc;
pub mod image;
pub mod layout;
pub(crate) mod object;
pub mod program;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_object;
