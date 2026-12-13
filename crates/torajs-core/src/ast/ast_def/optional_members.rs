//! The members a type or class declaration marks optional (`m?: T`,
//! `m?(): T`), keyed `(type, member)`.
//!
//! An optional member's annotation is respelled `__undef(T)`, which
//! alone also spells a required `T | undefined`, so the declaration's mark
//! is kept here. [`OptionalMembers::plain`] narrows it to the members
//! whose written type spells neither `null` nor `undefined` (the parser
//! added the wrapper itself): such a `number` member keeps an f64 slot
//! with the undefined sentinel in it, while `m?: T | null` boxes, as it
//! may hold `null`.

use std::collections::HashSet;
use std::sync::Arc;

use super::super::PropKey;

/// Optional markers owned by one parsed type declaration.
pub type TypeOptionalMembers = Arc<Vec<(PropKey, bool)>>;

#[derive(PartialEq, Debug, Clone, Default)]
pub struct OptionalMembers {
    /// Every optional member of an interface / object type declaration.
    pub all: HashSet<(String, PropKey)>,
    /// Every optional member of a type or class declaration whose
    /// written type spells neither `null` nor `undefined`.
    pub plain: HashSet<(String, PropKey)>,
    /// Some optional member neither set names: an inline object type's
    /// (`p: { a?: T }`), or a class field whose written type spells
    /// `null` / `undefined`.
    pub unnamed: bool,
    pub(crate) defer_type_declarations: bool,
    pub(crate) has_deferred_top_type: bool,
}

impl OptionalMembers {
    pub(crate) fn publish_type(&mut self, owner: &str, members: &[(PropKey, bool)]) {
        for (key, plain) in members {
            self.publish_member(owner, key, *plain);
        }
    }

    pub(crate) fn publish_member(&mut self, owner: &str, key: &PropKey, plain: bool) {
        self.all.insert((owner.to_string(), key.clone()));
        if plain {
            self.plain.insert((owner.to_string(), key.clone()));
        }
    }

    /// Parse one section without publishing its type declarations into the shared tables.
    pub(crate) fn defer_types<T>(
        ast: &mut crate::ast::Ast,
        parse: impl FnOnce(&mut crate::ast::Ast) -> Result<T, String>,
    ) -> (Result<T, String>, bool) {
        let stmt_start = ast.stmts.len();
        ast.optional_members.defer_type_declarations = true;
        let result = parse(ast);
        ast.optional_members.defer_type_declarations = false;
        let pending = std::mem::take(&mut ast.optional_members.has_deferred_top_type);
        if result.is_err() {
            ast.stmts.truncate(stmt_start);
        }
        (result, pending)
    }

    /// Whether the program writes no optional member (`m?`) at all.
    pub fn none(&self) -> bool {
        self.all.is_empty() && self.plain.is_empty() && !self.unnamed
    }

    /// Whether the declaration `owner` marks `key` optional ([`Self::all`]).
    /// The key is built only when the set has a member.
    pub fn declared(&self, owner: &str, key: &PropKey) -> bool {
        !self.all.is_empty() && self.all.contains(&(owner.to_string(), key.clone()))
    }

    /// Whether `key` is a plain optional member of `owner`
    /// ([`Self::plain`]).
    pub fn plain_at(&self, owner: &str, key: &PropKey) -> bool {
        !self.plain.is_empty() && self.plain.contains(&(owner.to_string(), key.clone()))
    }
}

#[cfg(test)]
thread_local! {
    static LIFTED: std::cell::RefCell<Option<[usize; 2]>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn record_lifted_members(tracking: bool, amount: usize) {
    LIFTED.with(|lifted| {
        if let Some(counts) = lifted.borrow_mut().as_mut() {
            counts[usize::from(tracking)] += amount;
        }
    });
}

#[cfg(test)]
pub(crate) fn counted_lifts(f: impl FnOnce()) -> [usize; 2] {
    LIFTED.replace(Some([0; 2]));
    f();
    LIFTED.take().unwrap()
}
