//! The spelling of a member name inside an object type annotation
//! (`__inlobj(name:T|..)`, `__struct(name:T|..)`).
//!
//! A name made of word characters (letters, digits, `_`, `$`) is
//! spelled as written. Any other name (`"x:y"`, `"a-b"`, `"1.5"`, the
//! empty name, one holding a lone surrogate) is spelled as the string
//! literal marker `__lits(<hex>)`: its payload is word bytes only, so no
//! reader that splits an annotation at `:`, `|`, `?` or a bracket can
//! cut it, and every name reads back as the key it was. A marker in a
//! name position is followed by the name's `:` or optional mark `?`,
//! which a literal type never is.

use std::borrow::Cow;

use torajs_wtf8::Wtf8;

use crate::ast::PropKey;
use crate::ast::type_ann::literal::Lit;

/// The spelling of the member name `key`.
pub(crate) fn spell_member(key: &Wtf8) -> Cow<'_, str> {
    if let Some(s) = key.as_str()
        && !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
    {
        return Cow::Borrowed(s);
    }
    Cow::Owned(super::literal_marker(&Lit::Str(key.into())))
}

/// One member of an object type annotation, `name:ann`.
pub(crate) fn member_row(key: &Wtf8, ann: &str) -> String {
    format!("{}:{ann}", spell_member(key))
}

/// The member name `spelled` (an optional mark already cut) stands
/// for; `None` for a malformed name marker.
pub(crate) fn read_member(spelled: &str) -> Option<PropKey> {
    if !spelled.starts_with("__lits(") {
        return Some(PropKey::from(spelled));
    }
    match super::parse_literal_marker(spelled)? {
        Lit::Str(s) => Some(PropKey::from(s)),
        _ => None,
    }
}

/// Whether the literal marker ending just before `after` sits in a
/// member-name position.
pub(super) fn names_a_member(after: &str) -> bool {
    after.starts_with([':', '?'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_round_trips() {
        for name in [
            "x",
            "$a_1",
            "café",
            "0",
            "x:y",
            "a-b",
            "1.5",
            "",
            "(x)",
            "__lits(61)",
        ] {
            let key = PropKey::from(name);
            let spelled = spell_member(&key);
            assert_eq!(read_member(&spelled), Some(key), "{name}");
        }
        assert_eq!(spell_member(&PropKey::from("a1")), "a1");
        assert_eq!(spell_member(&PropKey::from("x:y")), "__lits(783a79)");
    }

    #[test]
    fn a_lone_surrogate_round_trips() {
        let mut w = torajs_wtf8::Wtf8Buf::new();
        w.push_code_point(0xD800);
        let key = PropKey::from(w);
        assert_eq!(read_member(&spell_member(&key)), Some(key));
    }
}
