//! An order-preserving JSON reader (RFC 8259).
//!
//! `package.json` condition objects are matched in key insertion order
//! (Node's `PACKAGE_TARGET_RESOLVE` step 2.b), so objects keep their
//! entries as a list. A duplicated key keeps the position of its first
//! occurrence and the value of its last, which is what `JSON.parse` gives.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// Nesting deeper than this is rejected instead of recursing further.
pub const MAX_DEPTH: usize = 512;

/// A parsed JSON value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// `null`
    Null,
    /// `true` / `false`
    Bool(bool),
    /// A number, kept as its source text.
    Number(String),
    /// A string with escapes decoded.
    String(String),
    /// An array.
    Array(Vec<Value>),
    /// An object, in insertion order.
    Object(Object),
}

impl Value {
    /// The string, if this is a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// The object, if this is an object.
    pub fn as_object(&self) -> Option<&Object> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }
}

/// A JSON object whose entries keep their insertion order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Object {
    entries: Vec<(String, Value)>,
}

impl Object {
    /// The value under `key`.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Whether `key` is present.
    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// The entries in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// The keys in insertion order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(k, _)| k.as_str())
    }

    /// The number of distinct keys.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the object has no keys.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn insert(&mut self, key: String, value: Value) {
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => self.entries.push((key, value)),
        }
    }
}

/// Why a document is not valid JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum JsonErrorKind {
    /// Input ended inside a value.
    UnexpectedEnd,
    /// A byte that cannot start or continue the value here.
    UnexpectedByte,
    /// A malformed number.
    InvalidNumber,
    /// A malformed escape sequence.
    InvalidEscape,
    /// A `\u` escape names a surrogate that has no partner; such a string
    /// has no UTF-8 form.
    LoneSurrogate,
    /// A raw control character inside a string.
    ControlCharacter,
    /// Non-whitespace after the top-level value.
    TrailingCharacters,
    /// Nesting deeper than [`MAX_DEPTH`].
    TooDeep,
}

/// A JSON syntax error and the byte offset where it was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonError {
    pub(crate) kind: JsonErrorKind,
    pub(crate) offset: usize,
}

impl JsonError {
    /// What went wrong.
    pub fn kind(&self) -> JsonErrorKind {
        self.kind
    }

    /// Byte offset into the input.
    pub fn offset(&self) -> usize {
        self.offset
    }
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            JsonErrorKind::UnexpectedEnd => "unexpected end of input",
            JsonErrorKind::UnexpectedByte => "unexpected character",
            JsonErrorKind::InvalidNumber => "invalid number",
            JsonErrorKind::InvalidEscape => "invalid escape sequence",
            JsonErrorKind::LoneSurrogate => "unpaired surrogate escape",
            JsonErrorKind::ControlCharacter => "control character in string",
            JsonErrorKind::TrailingCharacters => "unexpected data after the value",
            JsonErrorKind::TooDeep => "nesting too deep",
        };
        write!(f, "{what} at byte {}", self.offset)
    }
}

impl core::error::Error for JsonError {}

/// Parse one JSON document.
///
/// ```
/// use torajs_resolve::json::{parse, Value};
/// let v = parse(r#"{"b": 1, "a": [true, null]}"#).unwrap();
/// let keys: Vec<_> = v.as_object().unwrap().keys().collect();
/// assert_eq!(keys, ["b", "a"]);
/// ```
///
/// # Errors
///
/// A [`JsonError`] for text that is not one RFC 8259 JSON value, for a
/// `\u` escape naming an unpaired surrogate, and for nesting deeper than
/// [`MAX_DEPTH`].
pub fn parse(text: &str) -> Result<Value, JsonError> {
    let mut p = Parser {
        text,
        src: text.as_bytes(),
        pos: 0,
    };
    p.skip_ws();
    let v = p.value(0)?;
    p.skip_ws();
    if p.pos != p.src.len() {
        return Err(p.err(JsonErrorKind::TrailingCharacters));
    }
    Ok(v)
}

mod parser;
use parser::Parser;

#[cfg(test)]
mod tests;
