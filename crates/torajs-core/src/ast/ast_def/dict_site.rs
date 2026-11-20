//! The parser's record of an index signature or a `Record<K, V>`.

/// An index signature or a `Record<K, V>` as written: source text and
/// byte offsets of the key, the value and each named member beside it.
#[derive(PartialEq, Debug, Clone)]
pub struct DictSite {
    pub record: bool,
    pub key_at: u32,
    pub key: String,
    pub key_src: String,
    pub value: String,
    pub value_src: String,
    /// `(name, annotation, annotation source, name offset)`.
    pub members: Vec<(String, String, String, u32)>,
}
