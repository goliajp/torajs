//! ES ToPropertyKey (§7.1.19) compile-time fold for literal keys —
//! chunk 745. One spelling shared by the parser's object-literal
//! numeric-key arm and the checker/SSA struct-index lanes, so
//! `{ 0: v }`, `g[0]`, and `g["0"]` all agree on the field name "0".

use core::fmt;
use core::ops::Deref;
use std::borrow::Cow;

use torajs_wtf8::{Wtf8, Wtf8Buf};

use super::{Ast, Expr, ExprId};

/// A property key as the program spelled it — a UTF-16 code-unit
/// sequence (§6.1.7), so a lone surrogate (`{ "\uD800": 1 }`) is a
/// key of its own and never collapses into U+FFFD. Backed by WTF-8:
/// byte equality is code-unit equality, so the derived `Eq` / `Hash`
/// / `Ord` are the spec's SameValue on keys. Identifier-shaped keys
/// (the overwhelming majority) are plain UTF-8 and `as_str` answers
/// `Some`; every site that needs a `&str` — a `format!` into a
/// synthetic name, a `HashMap<String, _>` lookup — reads `as_str()`
/// and decides what an ill-formed key means there.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct PropKey(Wtf8Buf);

/// Generic struct declaration index: name → (type-param names, field
/// annotation pairs, the plain optional members — `m?: T` with a type
/// that spells neither `null` nor `undefined`).
pub type GenericStructDecls = std::collections::HashMap<
    String,
    (
        Vec<String>,
        Vec<(PropKey, String)>,
        std::collections::HashSet<PropKey>,
    ),
>;

impl Ast {
    /// The entry of [`GenericStructDecls`] for the generic declaration
    /// `name` with the fields `fields`.
    pub fn generic_struct_decl(
        &self,
        name: &str,
        type_params: &[String],
        fields: &[(PropKey, String)],
    ) -> (
        Vec<String>,
        Vec<(PropKey, String)>,
        std::collections::HashSet<PropKey>,
    ) {
        let plain_optional = fields
            .iter()
            .filter(|(k, _)| self.optional_members.plain_at(name, k))
            .map(|(k, _)| k.clone())
            .collect();
        (type_params.to_vec(), fields.to_vec(), plain_optional)
    }
}

impl PropKey {
    /// `prefix` + `key`: the synthetic-name spelling (`__getter_x`).
    pub fn prefixed(prefix: &str, key: &Wtf8) -> PropKey {
        let mut b = Wtf8Buf::with_capacity(prefix.len() + key.len());
        b.push_str(prefix);
        b.push_wtf8(key);
        PropKey(b)
    }

    #[inline]
    pub fn as_wtf8(&self) -> &Wtf8 {
        self.0.as_wtf8()
    }

    /// Display-only spelling: lone surrogates become U+FFFD. Never
    /// feed this back into a key.
    pub fn to_string_lossy_owned(&self) -> String {
        self.0.to_string_lossy_owned()
    }

    /// Display-only spelling for a diagnostic, borrowed when the key
    /// is well-formed. The symbol spelling is
    /// [`super::mangle_key`]; there is deliberately no `Display` —
    /// a `format!` of a key would silently pick this.
    pub fn lossy(&self) -> Cow<'_, str> {
        self.0.to_string_lossy()
    }

    /// The bytes as a `Wtf8Buf` (an `Expr::String` literal payload).
    pub fn into_wtf8buf(self) -> Wtf8Buf {
        self.0
    }
}

impl From<PropKey> for Wtf8Buf {
    #[inline]
    fn from(k: PropKey) -> Wtf8Buf {
        k.0
    }
}

impl Deref for PropKey {
    type Target = Wtf8;
    #[inline]
    fn deref(&self) -> &Wtf8 {
        self.0.as_wtf8()
    }
}

impl core::borrow::Borrow<Wtf8> for PropKey {
    #[inline]
    fn borrow(&self) -> &Wtf8 {
        self.0.as_wtf8()
    }
}

impl AsRef<Wtf8> for PropKey {
    #[inline]
    fn as_ref(&self) -> &Wtf8 {
        self.0.as_wtf8()
    }
}

impl From<String> for PropKey {
    #[inline]
    fn from(s: String) -> PropKey {
        PropKey(Wtf8Buf::from(s))
    }
}

impl From<&str> for PropKey {
    #[inline]
    fn from(s: &str) -> PropKey {
        PropKey(Wtf8Buf::from(s))
    }
}

impl From<&String> for PropKey {
    #[inline]
    fn from(s: &String) -> PropKey {
        PropKey(Wtf8Buf::from(s.as_str()))
    }
}

impl From<Wtf8Buf> for PropKey {
    #[inline]
    fn from(b: Wtf8Buf) -> PropKey {
        PropKey(b)
    }
}

impl From<&Wtf8> for PropKey {
    #[inline]
    fn from(w: &Wtf8) -> PropKey {
        PropKey(Wtf8Buf::from(w))
    }
}

impl PartialEq<str> for PropKey {
    #[inline]
    fn eq(&self, o: &str) -> bool {
        self.0 == *o
    }
}

impl PartialEq<&str> for PropKey {
    #[inline]
    fn eq(&self, o: &&str) -> bool {
        self.0 == **o
    }
}

impl PartialEq<String> for PropKey {
    #[inline]
    fn eq(&self, o: &String) -> bool {
        self.0 == *o
    }
}

impl PartialEq<Wtf8> for PropKey {
    #[inline]
    fn eq(&self, o: &Wtf8) -> bool {
        self.0 == *o
    }
}

impl PartialEq<Wtf8Buf> for PropKey {
    #[inline]
    fn eq(&self, o: &Wtf8Buf) -> bool {
        self.0 == *o
    }
}

impl PartialEq<PropKey> for Wtf8Buf {
    #[inline]
    fn eq(&self, o: &PropKey) -> bool {
        *self == o.0
    }
}

impl PartialEq<PropKey> for str {
    #[inline]
    fn eq(&self, o: &PropKey) -> bool {
        o.0 == *self
    }
}

impl PartialEq<PropKey> for &str {
    #[inline]
    fn eq(&self, o: &PropKey) -> bool {
        o.0 == **self
    }
}

impl PartialEq<PropKey> for String {
    #[inline]
    fn eq(&self, o: &PropKey) -> bool {
        o.0 == *self
    }
}

impl fmt::Debug for PropKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// ES Number-to-property-key spelling: §7.1.19 ToPropertyKey is
/// §7.1.17 ToString, which for a Number is §6.1.6.1.20 Number::toString
/// — the same bytes the runtime's `String(n)` produces. A literal key
/// is spelled by that rule, not by the source text or by Rust's float
/// formatting: `get 0.0000001()` names "1e-7", `1e21` names "1e+21",
/// `0x10` names "16". ToString(-0) is "0".
pub fn number_prop_key(n: f64) -> PropKey {
    let mut buf = [0u8; 32];
    let n = if n == 0.0 { 0.0 } else { n };
    let len = torajs_fmt::dtoa::format_f64_into(n, &mut buf);
    PropKey::from(
        core::str::from_utf8(&buf[..len])
            .expect("Number::toString writes ASCII")
            .to_string(),
    )
}

/// A compile-time literal index expression folded to its property
/// key (`g[0]` → "0", `g["0"]` → "0"); `None` for dynamic indices.
/// Identifier-shaped string literals never reach the Index shape
/// (the parser's V3-18 wedge folds them to Member), so hits here
/// are numeric keys and non-identifier string keys.
pub fn literal_prop_key(ast: &Ast, index: ExprId) -> Option<PropKey> {
    match ast.get_expr(index) {
        Expr::Number(n) => Some(number_prop_key(*n)),
        Expr::String(s) => Some(PropKey::from(s.clone())),
        _ => None,
    }
}

/// The array index (§6.1.7) a key spells: the canonical decimal form of
/// an integer below 2^32 - 1. `"01"`, `"-1"` and `"4294967295"` are
/// plain string keys.
pub fn array_index(key: &Wtf8) -> Option<u32> {
    let b = key.as_bytes();
    if b.is_empty() || b.len() > 10 || (b[0] == b'0' && b.len() > 1) {
        return None;
    }
    let mut v: u64 = 0;
    for &c in b {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + u64::from(c - b'0');
    }
    (v < u64::from(u32::MAX)).then_some(v as u32)
}

/// §10.1.11.1 OrdinaryOwnPropertyKeys over keys given in creation
/// order: the positions of the array-index keys by ascending index,
/// then every other position as given. A layout's slots keep their
/// declaration order; only the walks that enumerate it read this.
pub fn own_key_order<'a>(keys: impl Iterator<Item = &'a Wtf8>) -> Vec<usize> {
    let mut ints: Vec<(u32, usize)> = Vec::new();
    let mut rest: Vec<usize> = Vec::new();
    for (i, k) in keys.enumerate() {
        match array_index(k) {
            Some(v) => ints.push((v, i)),
            None => rest.push(i),
        }
    }
    ints.sort_unstable();
    ints.into_iter().map(|(_, i)| i).chain(rest).collect()
}

#[cfg(test)]
mod own_key_order_tests {
    use super::*;

    #[test]
    fn array_index_bounds() {
        let ix = |s: &str| array_index(Wtf8::new(s));
        assert_eq!(ix("0"), Some(0));
        assert_eq!(ix("4294967294"), Some(4294967294));
        assert_eq!(ix("4294967295"), None);
        assert_eq!(ix("01"), None);
        assert_eq!(ix("-1"), None);
        assert_eq!(ix("1.5"), None);
        assert_eq!(ix(""), None);
        assert_eq!(ix("99999999999"), None);
    }

    #[test]
    fn integer_keys_first_ascending() {
        let keys = ["b", "10", "a", "2", "01", "4294967294"];
        let order = own_key_order(keys.iter().map(|k| Wtf8::new(k)));
        assert_eq!(order, vec![3, 1, 5, 0, 2, 4]);
    }
}
