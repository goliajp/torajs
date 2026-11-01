//! The regex literals the build bakes into the image.

/// One regex literal baked at build time. `index` is the position in
/// [`crate::ssa::Module::baked_regex_entries`]; the link composes the symbol names
/// from it (`__torajs_regex_image_<index>`, and
/// `___torajs_baked_regex_<index>` for the DFA meta).
#[derive(Debug, Clone)]
pub struct BakedRegexEntry {
    pub index: u32,
    /// `torajs_regex::image::encode` of the literal's compiled form.
    pub image: Vec<u8>,
    pub dfa: Option<BakedDfa>,
}

impl BakedRegexEntry {
    /// The symbol the link places entry `index`'s image at.
    pub fn image_sym(index: u32) -> String {
        format!("__torajs_regex_image_{index}")
    }
}

/// A literal's host-built DFA table. `states_payload` is the raw byte
/// image of `[DfaState; states_len]` in the `#[repr(C)] DfaState`
/// layout (`torajs_regex::dfa::DfaState`), which the runtime view
/// reads back with `from_raw_parts(states_ptr, states_len)`. The four
/// start indices match `DfaProgram::{start, start_mid,
/// start_mid_word, start_mid_nonword}`.
#[derive(Debug, Clone)]
pub struct BakedDfa {
    pub states_payload: Vec<u8>,
    pub states_len: u32,
    pub start: u32,
    pub start_mid: u32,
    pub start_mid_word: u32,
    pub start_mid_nonword: u32,
    /// Mirror of `DfaProgram::any_accept_before_byte`, at offset 28
    /// of the emitted `BakedDfaMeta`.
    pub any_accept_before_byte: bool,
}
