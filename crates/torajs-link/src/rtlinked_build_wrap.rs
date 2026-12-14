//! Wrapping a runtime name in the prelinked image: when a member
//! defines `__wrap_<X>`, every reference to `<X>` binds to the wrapper
//! and `__real_<X>` binds to the original definition.

use crate::resolve::{Defined, SymLookup, SymTable};
use crate::rtlinked_build::RtLinkedBuildError;
use crate::symbol::ImageName;

const WRAP: &str = "___wrap_";

/// `___real_<X>` for every `___wrap_<X>` among `names`, sorted, unique.
pub(crate) fn real_names<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let set: std::collections::BTreeSet<String> = names
        .filter_map(|n| n.strip_prefix(WRAP))
        .map(|x| format!("___real_{x}"))
        .collect();
    set.into_iter().collect()
}

/// Bind `_<X>` to `___wrap_<X>` and `___real_<X>` to the original
/// `_<X>`, for every wrapper `table` holds. Returns how many names
/// were wrapped.
pub(crate) fn apply(table: &mut SymTable) -> Result<usize, RtLinkedBuildError> {
    let wraps: Vec<String> = table
        .keys()
        .map(|k| k.spelled().to_string())
        .filter(|k| k.starts_with(WRAP))
        .collect();
    for w in &wraps {
        let x = &w[WRAP.len()..];
        let target = format!("_{x}");
        let real = table.image_vaddr(ImageName::read(&target)).ok_or_else(|| {
            RtLinkedBuildError::Unsupported(format!("wrapper {w} has nothing to wrap"))
        })?;
        let wrap = table
            .image_vaddr(ImageName::read(w))
            .expect("a key of the table");
        table.define(Defined::Member(ImageName::read(&target)), wrap);
        table.define(
            Defined::Member(ImageName::read(&format!("___real_{x}"))),
            real,
        );
    }
    Ok(wraps.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(table: &SymTable, name: &str) -> Option<u64> {
        table.image_vaddr(ImageName::read(name))
    }

    #[test]
    fn no_wrapper_leaves_the_table() {
        let mut table = SymTable::test_addresses([("_f", 0x100), ("_g", 0x200)]);
        let before = table.clone();
        assert_eq!(apply(&mut table).unwrap(), 0);
        assert_eq!(table, before);
    }

    #[test]
    fn wrapper_takes_the_name() {
        let mut table = SymTable::test_addresses([("_f", 0x100), ("___wrap_f", 0x200)]);
        assert_eq!(apply(&mut table).unwrap(), 1);
        assert_eq!(addr(&table, "_f"), Some(0x200));
        assert_eq!(addr(&table, "___wrap_f"), Some(0x200));
    }

    #[test]
    fn real_keeps_the_original() {
        let mut table = SymTable::test_addresses([("_f", 0x100), ("___wrap_f", 0x200)]);
        apply(&mut table).unwrap();
        assert_eq!(addr(&table, "___real_f"), Some(0x100));
    }

    #[test]
    fn wrapper_without_target_is_refused() {
        let mut table = SymTable::test_addresses([("___wrap_f", 0x200)]);
        match apply(&mut table) {
            Err(RtLinkedBuildError::Unsupported(m)) => {
                assert_eq!(m, "wrapper ___wrap_f has nothing to wrap")
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn real_names_are_sorted_and_unique() {
        let names = ["___wrap_g", "_f", "___wrap_f", "___wrap_g", "___real_h"];
        assert_eq!(
            real_names(names.into_iter()),
            vec!["___real_f".to_string(), "___real_g".to_string()]
        );
    }
}
