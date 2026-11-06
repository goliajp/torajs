//! The field lines of a parsed head.

use alloc::string::String;
use alloc::vec::Vec;
use core::slice;

/// One field line: the name as received, the value without surrounding
/// whitespace.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Header {
    pub(crate) name: String,
    pub(crate) value: Vec<u8>,
}

impl Header {
    /// The field name, in the case it was received in.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The field value. It may hold obs-text (bytes from 0x80), so it is
    /// bytes rather than a `str`.
    pub fn value(&self) -> &[u8] {
        &self.value
    }
}

/// The field lines of a head, in the order received.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Headers {
    pub(crate) entries: Vec<Header>,
}

impl Headers {
    /// The number of field lines.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no field lines.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The field lines in the order received.
    pub fn iter(&self) -> slice::Iter<'_, Header> {
        self.entries.iter()
    }

    /// The value of the first field line named `name`, compared without
    /// regard to ASCII case.
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.get_all(name).next()
    }

    /// The values of every field line named `name`, in order.
    pub fn get_all<'a, 'n>(
        &'a self,
        name: &'n str,
    ) -> impl Iterator<Item = &'a [u8]> + use<'a, 'n> {
        self.entries
            .iter()
            .filter(move |h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_slice())
    }

    /// Whether the comma-separated lists of every `name` field line hold
    /// `token`, compared without regard to ASCII case.
    pub fn has_token(&self, name: &str, token: &str) -> bool {
        self.get_all(name)
            .flat_map(crate::syntax::list_elements)
            .any(|e| e.eq_ignore_ascii_case(token.as_bytes()))
    }
}

impl<'a> IntoIterator for &'a Headers {
    type Item = &'a Header;
    type IntoIter = slice::Iter<'a, Header>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
