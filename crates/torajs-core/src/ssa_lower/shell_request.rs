//! What one lowering learns about the shells a run-time address lookup
//! needs ([`crate::ssa_lower_call_fn_cell::dynamic`]). The lookup finds
//! a function's object by comparing a bare code address with every
//! function that has a shell, so a function whose address the lowering
//! emitted and that has no shell has no object to answer with. The
//! lowering notes each emitted address and the shelled functions the
//! lookup compares with; the difference leaves lowering as
//! `Module::shell_requests`, and the driver compiles again with those
//! shells asked for (`Ast::shell_requests`). A program that emits no
//! lookup asks for nothing and compiles once.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

/// The notes of one lowering, kept with its module scans so every body
/// writes the same set.
#[derive(Default)]
pub(crate) struct ShellNotes {
    addrs: RefCell<BTreeSet<String>>,
    shelled: RefCell<BTreeSet<String>>,
    lookup: Cell<bool>,
}

impl ShellNotes {
    /// The bare code address of the top-level function `name` was emitted.
    pub(crate) fn note_addr(&self, name: &str) {
        if !self.addrs.borrow().contains(name) {
            self.addrs.borrow_mut().insert(name.to_string());
        }
    }

    /// A run-time address lookup was emitted, comparing with the shelled
    /// functions `targets`.
    pub(crate) fn note_lookup<'a>(&self, targets: impl Iterator<Item = &'a str>) {
        self.lookup.set(true);
        let mut s = self.shelled.borrow_mut();
        for t in targets {
            if !s.contains(t) {
                s.insert(t.to_string());
            }
        }
    }

    /// Fold in what a body lowered with its own scans noted.
    pub(crate) fn absorb(&self, other: &ShellNotes) {
        self.addrs.borrow_mut().extend(other.addrs.take());
        self.shelled.borrow_mut().extend(other.shelled.take());
        self.lookup.set(self.lookup.get() | other.lookup.get());
    }

    /// The functions this lowering asks shells for: with a lookup
    /// emitted, every function whose address it emitted and that the
    /// lookup does not compare with; without one, none.
    pub(crate) fn requests(&self) -> BTreeSet<String> {
        if !self.lookup.get() {
            return BTreeSet::new();
        }
        let shelled = self.shelled.borrow();
        self.addrs.borrow().difference(&shelled).cloned().collect()
    }
}

/// Print, when `TORAJS_FNREPR_STATS` is set, each function of `input`
/// still asked for after the compile that had it asked: its shell was
/// not minted, and the lookup raises a TypeError when it meets the
/// function's address.
pub fn report_missing(input: &str, missing: &BTreeSet<String>) {
    if !crate::ast_closure_param_tag::fn_repr::on() {
        return;
    }
    for name in missing {
        crate::ast_closure_param_tag::fn_repr::emit(&["shell-missing", input, name]);
    }
}
