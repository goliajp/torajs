//! The program's record of the type parameters its generic function
//! types bind (`<T, U extends T>(x: T, u: U) => T`).
//!
//! The parser spells each reference to one as a reserved name
//! `__gT<n>` so the plain `__fn(..)->(..)` encoding still says which
//! lanes one parameter ties together. The record keeps what that
//! spelling drops: the name the program wrote, for diagnostics, and
//! whether the parameter has a constraint, which may relate it to
//! another one.

use std::cell::RefCell;
use std::collections::HashSet;

use crate::ast::Ast;
use crate::ast::type_ann::fnsig::{GENERIC_FN_TYPE_PARAM, is_generic_fn_type_param};

/// One minted type parameter of a generic function type.
#[derive(PartialEq, Debug, Clone)]
pub struct GenericFnTypeParam {
    /// The reserved name references read as (`__gT<n>`).
    pub minted: String,
    /// The name the program wrote.
    pub name: String,
    /// Whether it was declared with an `extends` constraint.
    pub constrained: bool,
}

/// Mint a fresh reserved name for the type parameter `name` and record
/// it. The counter is the record's own, so every parse feeding one Ast
/// continues it, and a spelling the program wrote itself (`taken`, its
/// `__`-prefixed identifiers) is skipped.
pub(crate) fn mint(
    record: &mut Vec<GenericFnTypeParam>,
    taken: &HashSet<String>,
    name: &str,
    constrained: bool,
) -> String {
    let mut n = record.last().map_or(0, |g| next_index(&g.minted));
    let minted = loop {
        let cand = format!("{GENERIC_FN_TYPE_PARAM}{n}");
        if !taken.contains(&cand) {
            break cand;
        }
        n += 1;
    };
    record.push(GenericFnTypeParam {
        minted: minted.clone(),
        name: name.to_string(),
        constrained,
    });
    minted
}

fn next_index(minted: &str) -> u64 {
    minted[GENERIC_FN_TYPE_PARAM.len()..]
        .parse::<u64>()
        .map_or(0, |n| n + 1)
}

/// The record entry of the reserved name `minted`.
pub(crate) fn find<'a>(
    record: &'a [GenericFnTypeParam],
    minted: &str,
) -> Option<&'a GenericFnTypeParam> {
    if !is_generic_fn_type_param(minted) {
        return None;
    }
    record.iter().find(|g| g.minted == minted)
}

/// `spelling` with each reserved name in it minted afresh, one new name
/// per distinct old one: a copy of a generic function type (an alias
/// inlined at a use site) binds its own parameters.
pub(crate) fn respell(
    spelling: &str,
    record: &mut Vec<GenericFnTypeParam>,
    taken: &HashSet<String>,
) -> String {
    let mut renamed: Vec<(String, String)> = Vec::new();
    let mut out = String::with_capacity(spelling.len());
    let mut word_at = None;
    let tail = std::iter::once((spelling.len(), ' '));
    for (i, c) in spelling.char_indices().chain(tail) {
        if c.is_ascii_alphanumeric() || c == '_' || c == '%' {
            word_at.get_or_insert(i);
            continue;
        }
        if let Some(start) = word_at.take() {
            let word = &spelling[start..i];
            let new = match (
                renamed.iter().find(|(old, _)| old == word),
                find(record, word),
            ) {
                (Some((_, new)), _) => new.clone(),
                (None, Some(g)) => {
                    let (name, constrained) = (g.name.clone(), g.constrained);
                    let new = mint(record, taken, &name, constrained);
                    renamed.push((word.to_string(), new.clone()));
                    new
                }
                (None, None) => word.to_string(),
            };
            out.push_str(&new);
        }
        if i < spelling.len() {
            out.push(c);
        }
    }
    out
}

/// The record taken out of an Ast while a rewrite that only borrows it
/// copies spellings ([`respell`]); [`Self::put_back`] returns it.
pub(crate) struct Respell(RefCell<(Vec<GenericFnTypeParam>, HashSet<String>)>);

impl Respell {
    pub(crate) fn take(ast: &mut Ast) -> Self {
        let record = std::mem::take(&mut ast.generic_fn_type_params);
        Respell(RefCell::new((record, ast.source_dunder_idents.clone())))
    }

    pub(crate) fn copy(&self, spelling: &str) -> String {
        let (record, taken) = &mut *self.0.borrow_mut();
        respell(spelling, record, taken)
    }

    pub(crate) fn put_back(self, ast: &mut Ast) {
        ast.generic_fn_type_params = self.0.into_inner().0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minting_skips_a_spelling_the_program_wrote() {
        let taken: HashSet<String> = ["__gT0".to_string()].into();
        let mut record = Vec::new();
        assert_eq!(mint(&mut record, &taken, "T", false), "__gT1");
        assert_eq!(mint(&mut record, &taken, "U", true), "__gT2");
        assert!(find(&record, "__gT2").is_some_and(|g| g.name == "U" && g.constrained));
    }

    #[test]
    fn respelling_gives_each_copy_its_own_names() {
        let taken = HashSet::new();
        let mut record = Vec::new();
        let t = mint(&mut record, &taken, "T", false);
        let spelling = format!("__fn({t}|number)->({t}[])");
        assert_eq!(
            respell(&spelling, &mut record, &taken),
            "__fn(__gT1|number)->(__gT1[])"
        );
        assert_eq!(
            respell(&spelling, &mut record, &taken),
            "__fn(__gT2|number)->(__gT2[])"
        );
        assert_eq!(record.len(), 3);
        assert!(record.iter().all(|g| g.name == "T"));
    }
}
