//! Mach-O string-table builder for the `.o` writer. The `LC_SYMTAB`
//! / `nlist_64` vocabulary it pairs with lives in `torajs_macho::symtab`.

pub use torajs_macho::symtab::*;

/// Mach-O string-table builder. Apple's convention pre-populates
/// the table with a single `\0` so index 0 holds the empty string
/// sentinel; every real name lives at a non-zero index. `add`
/// returns the byte offset of the name's first character so the
/// caller can stash it in `nlist_64.n_strx`.
///
/// No interning — duplicate names get duplicate entries. The
/// linker doesn't care, and #7's caller stitches one symbol at a
/// time so the dup-name case shouldn't fire in practice.
#[derive(Debug, Clone, Default)]
pub struct StringTable {
    bytes: Vec<u8>,
}

impl StringTable {
    /// Build an empty string table with the sentinel `\0` already
    /// installed at byte 0.
    pub fn new() -> Self {
        Self { bytes: vec![0u8] }
    }

    /// Append `name` (NUL-terminated) and return its starting
    /// byte offset.
    pub fn add(&mut self, name: &str) -> u32 {
        let offset = self.bytes.len() as u32;
        self.bytes.extend_from_slice(name.as_bytes());
        self.bytes.push(0);
        offset
    }

    /// Raw byte length — what goes into `symtab_command.strsize`.
    pub fn len(&self) -> u32 {
        self.bytes.len() as u32
    }

    /// `true` only when the table holds nothing but the sentinel
    /// `\0` (no real entries).
    pub fn is_empty(&self) -> bool {
        self.bytes.len() <= 1
    }

    /// Borrow the raw byte buffer for writing to the output stream.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_table_sentinel_at_zero() {
        let st = StringTable::new();
        assert_eq!(st.len(), 1);
        assert!(st.is_empty());
        assert_eq!(st.as_bytes(), &[0u8]);
    }

    #[test]
    fn string_table_add_returns_offset_and_nul_terminates() {
        let mut st = StringTable::new();
        let foo = st.add("_foo");
        let bar = st.add("_bar");

        // First real entry starts at offset 1 (after sentinel)
        assert_eq!(foo, 1);
        // "_bar" follows: 1 (offset) + 4 ("_foo") + 1 (NUL) = 6
        assert_eq!(bar, 6);
        // strsize = sentinel + "_foo\0" + "_bar\0" = 1 + 5 + 5 = 11
        assert_eq!(st.len(), 11);
        assert!(!st.is_empty());
        // Byte layout: \0 _ f o o \0 _ b a r \0
        assert_eq!(
            st.as_bytes(),
            &[0u8, b'_', b'f', b'o', b'o', 0, b'_', b'b', b'a', b'r', 0]
        );
    }

    #[test]
    fn string_table_duplicate_names_allowed() {
        let mut st = StringTable::new();
        let a = st.add("_x");
        let b = st.add("_x");
        // No interning — different offsets.
        assert_ne!(a, b);
        assert_eq!(a, 1);
        assert_eq!(b, 4); // 1 + "_x\0" = 4
    }
}
