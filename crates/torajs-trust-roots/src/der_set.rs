//! An insertion-ordered set of byte strings.

use alloc::boxed::Box;
use alloc::vec::Vec;

/// DER encodings, each kept once, in the order first inserted.
///
/// Two encodings are the same certificate exactly when their bytes are
/// equal: DER has one encoding per value.
///
/// ```
/// use torajs_trust_roots::DerSet;
///
/// let mut set = DerSet::new();
/// assert!(set.insert(b"b"));
/// assert!(set.insert(b"a"));
/// assert!(!set.insert(b"b"));
/// assert_eq!(set.iter().collect::<Vec<_>>(), [b"b", b"a"]);
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DerSet {
    items: Vec<Box<[u8]>>,
    // indices into `items`, sorted by content
    sorted: Vec<usize>,
}

impl DerSet {
    /// An empty set.
    #[must_use]
    pub const fn new() -> Self {
        DerSet {
            items: Vec::new(),
            sorted: Vec::new(),
        }
    }

    /// Adds a copy of `der` unless an equal encoding is already in the
    /// set; returns whether it was added.
    pub fn insert(&mut self, der: &[u8]) -> bool {
        match self.position(der) {
            Ok(_) => false,
            Err(at) => {
                self.sorted.insert(at, self.items.len());
                self.items.push(der.into());
                true
            }
        }
    }

    /// Whether an encoding equal to `der` is in the set.
    #[must_use]
    pub fn contains(&self, der: &[u8]) -> bool {
        self.position(der).is_ok()
    }

    /// How many encodings the set holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the set is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The encodings, in the order first inserted.
    #[must_use]
    pub fn iter(&self) -> Iter<'_> {
        Iter(self.items.iter())
    }

    /// The encodings, in the order first inserted.
    #[must_use]
    pub fn into_vec(self) -> Vec<Box<[u8]>> {
        self.items
    }

    fn position(&self, der: &[u8]) -> Result<usize, usize> {
        self.sorted.binary_search_by(|&i| (*self.items[i]).cmp(der))
    }
}

impl IntoIterator for DerSet {
    type Item = Box<[u8]>;
    type IntoIter = alloc::vec::IntoIter<Box<[u8]>>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a> IntoIterator for &'a DerSet {
    type Item = &'a [u8];
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

impl<'a> Extend<&'a [u8]> for DerSet {
    fn extend<I: IntoIterator<Item = &'a [u8]>>(&mut self, iter: I) {
        for der in iter {
            self.insert(der);
        }
    }
}

impl<'a> FromIterator<&'a [u8]> for DerSet {
    fn from_iter<I: IntoIterator<Item = &'a [u8]>>(iter: I) -> Self {
        let mut set = DerSet::new();
        set.extend(iter);
        set
    }
}

/// Iterator over the encodings of a [`DerSet`], in insertion order.
#[derive(Clone, Debug)]
pub struct Iter<'a>(core::slice::Iter<'a, Box<[u8]>>);

impl<'a> Iterator for Iter<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        self.0.next().map(|b| &**b)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for Iter<'_> {}

impl core::iter::FusedIterator for Iter<'_> {}

#[cfg(test)]
mod tests {
    use super::DerSet;
    use std::boxed::Box;
    use std::vec::Vec;

    #[test]
    fn order_and_dedup() {
        let mut set = DerSet::new();
        for der in [&b"c"[..], b"a", b"c", b"", b"ab", b"a", b""] {
            set.insert(der);
        }
        assert_eq!(set.len(), 4);
        assert_eq!(
            set.iter().collect::<Vec<_>>(),
            [&b"c"[..], b"a", b"", b"ab"]
        );
        assert!(set.contains(b"ab"));
        assert!(!set.contains(b"b"));
    }

    #[test]
    fn collect_and_extend() {
        let mut set: DerSet = [&b"b"[..], b"a", b"b"].into_iter().collect();
        set.extend([&b"a"[..], b"c"]);
        assert_eq!(set.iter().collect::<Vec<_>>(), [&b"b"[..], b"a", b"c"]);
        let owned: Vec<_> = set.into_iter().collect();
        assert_eq!(owned, [&b"b"[..], b"a", b"c"].map(Box::<[u8]>::from));
    }

    #[test]
    fn public_types_are_send_and_sync() {
        fn check<T: Send + Sync>() {}
        check::<DerSet>();
        check::<super::Iter<'_>>();
        check::<crate::FsError>();
        check::<crate::trust_settings::Merge>();
        check::<crate::trust_settings::Settings<'_>>();
        #[cfg(target_os = "macos")]
        check::<crate::darwin::Error>();
    }
}
