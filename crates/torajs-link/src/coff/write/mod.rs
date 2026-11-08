//! Writing a PE32+ executable for x64 Windows from sections already
//! laid out: [`layout`] fixes every address from the sections' sizes,
//! the imports and the TLS template, and [`image`] writes the headers,
//! the section bytes and the tables the link synthesizes (import
//! directory with its lookup and address tables, TLS directory with
//! its index slot and empty callback array).
//!
//! Nothing in `tr` calls this module yet, so no `tr` links it.

pub mod image;
pub mod layout;

#[cfg(test)]
mod tests;
