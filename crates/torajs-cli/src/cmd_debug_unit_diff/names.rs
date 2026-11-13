//! The names a whole program and a unit spell differently for the same
//! function or global: the program prefixes a module's colliding names
//! with `__m<n>_` (`modules/deconflict.rs`), and numbers closures
//! program-wide, so the unit's `__closure_0` may be the program's
//! `__closure_3`.

use std::collections::HashMap;

use super::Norm;

/// `s` without each `__m<n>_` the program's deconfliction put in it.
pub(super) fn unmangle(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("__m") {
        let after = &rest[i + 3..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && after[digits..].starts_with('_') {
            out.push_str(&rest[..i]);
            rest = &after[digits + 1..];
        } else {
            out.push_str(&rest[..i + 3]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The closure number `s` names, and `s` with the number left out.
fn closure(s: &str) -> Option<(String, u32)> {
    const P: &str = "__closure_";
    let i = s.find(P)? + P.len();
    let digits = s[i..].bytes().take_while(u8::is_ascii_digit).count();
    let n = s[i..i + digits].parse().ok()?;
    Some((format!("{}#{}", &s[..i], &s[i + digits..]), n))
}

/// Each program closure number → the unit's number for that closure,
/// learned from relocations the two sides make at the same offset.
#[derive(Default)]
pub(super) struct Closures(HashMap<u32, u32>);

impl Closures {
    /// Learn what a relocation of `ours` and one of `theirs` at the
    /// same offset and of the same kind, both naming a closure the same
    /// way but for its number, say; whether something new was learned.
    pub(super) fn learn(&mut self, ours: &[Norm], theirs: &[Norm]) -> bool {
        let by_at: HashMap<(u32, &str), &str> = (theirs.iter())
            .map(|(at, k, t)| ((*at, *k), t.as_str()))
            .collect();
        let mut learned = false;
        for (at, k, t) in ours {
            let Some(u) = by_at.get(&(*at, *k)) else {
                continue;
            };
            if let (Some((a, p)), Some((b, q))) = (closure(t), closure(u))
                && a == b
                && !self.0.contains_key(&p)
            {
                self.0.insert(p, q);
                learned = true;
            }
        }
        learned
    }

    /// `s` with the closure it names, if any, numbered as the unit does.
    pub(super) fn renumber(&self, s: &str) -> String {
        match closure(s).and_then(|(t, n)| Some((t, *self.0.get(&n)?))) {
            Some((t, n)) => t.replacen('#', &n.to_string(), 1),
            None => s.to_string(),
        }
    }

    /// The unit's name for the function `s`: `None` for a closure whose
    /// number nothing has matched yet, which may be the program's own.
    pub(super) fn unit_name(&self, s: &str) -> Option<String> {
        match closure(s) {
            Some((_, n)) if !self.0.contains_key(&n) => None,
            _ => Some(self.renumber(s)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Closures, unmangle};

    #[test]
    fn deconflicted_names_read_as_the_unit_spells_them() {
        assert_eq!(unmangle("__m1_errorMonitor"), "errorMonitor");
        assert_eq!(
            unmangle("__new___m7___CodedTypeError"),
            "__new___CodedTypeError"
        );
        assert_eq!(unmangle("__forward___m11___unwrap"), "__forward___unwrap");
        assert_eq!(unmangle("__map_x"), "__map_x");
        assert_eq!(unmangle("__m2"), "__m2");
    }

    #[test]
    fn a_closure_takes_the_number_the_same_offset_names_in_the_unit() {
        let mut c = Closures::default();
        let ours = [(8, "page21", "__env_drop___closure_3".to_string())];
        let theirs = [(8, "page21", "__env_drop___closure_0".to_string())];
        assert!(c.learn(&ours, &theirs));
        assert!(!c.learn(&ours, &theirs));
        assert_eq!(c.renumber("__boxed___closure_3"), "__boxed___closure_0");
        assert_eq!(c.renumber("__closure_4"), "__closure_4");
        assert_eq!(
            c.unit_name("__env_trace___closure_3").as_deref(),
            Some("__env_trace___closure_0")
        );
        assert_eq!(c.unit_name("__closure_4"), None);
        assert_eq!(c.unit_name("__cm_A__f").as_deref(), Some("__cm_A__f"));
    }
}
