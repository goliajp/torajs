//! What the settling found, one tab-separated line per fact on stderr
//! (`TORAJS_THROW_SETTLE_DUMP=1`): `THROW-SETTLE <kind> <round> ...`.

use std::collections::BTreeMap;
use std::fmt::Display;

use crate::ssa::{Callee, FuncId, Module};

/// The settling's tallies and, when asked, its lines.
pub(super) struct Out {
    round: u32,
    on: bool,
    /// the findings that break an invariant, by kind
    pub(super) issues: BTreeMap<&'static str, u64>,
    steps: BTreeMap<&'static str, u64>,
}

impl Out {
    pub(super) fn new(round: u32, on: bool) -> Out {
        Out {
            round,
            on,
            issues: BTreeMap::new(),
            steps: BTreeMap::new(),
        }
    }

    pub(super) fn line(&self, kind: &str, fields: &[&dyn Display]) {
        if !self.on {
            return;
        }
        let mut s = format!("THROW-SETTLE\t{kind}\t{}", self.round);
        for f in fields {
            s.push('\t');
            s.push_str(&f.to_string());
        }
        eprintln!("{s}");
    }

    /// A finding that breaks an invariant: counted, and printed.
    pub(super) fn issue(&mut self, kind: &'static str, fields: &[&dyn Display]) {
        *self.issues.entry(kind).or_default() += 1;
        self.line(kind, fields);
    }

    pub(super) fn step(&mut self, name: &'static str, n: u64) {
        *self.steps.entry(name).or_default() += n;
    }

    pub(super) fn finish(&self) {
        for (name, n) in &self.steps {
            self.line("step", &[name, n]);
        }
        for (name, n) in &self.issues {
            self.line("issue-count", &[name, n]);
        }
    }
}

pub(super) fn fn_name(module: &Module, f: FuncId) -> &str {
    module.funcs[f.0 as usize].name.as_str()
}

/// A callee as the dump writes it: a slot as its bodies joined by `|`
/// in brackets, an unknown callee as `?`.
pub(super) fn callee(module: &Module, c: &Callee) -> String {
    match c {
        Callee::Fn(f) => fn_name(module, *f).to_string(),
        Callee::Slot(l) => {
            let names: Vec<&str> = l.iter().map(|f| fn_name(module, *f)).collect();
            format!("[{}]", names.join("|"))
        }
        Callee::Unknown => "?".to_string(),
    }
}

pub(super) fn callees(module: &Module, cs: &[Callee]) -> String {
    let v: Vec<String> = cs.iter().map(|c| callee(module, c)).collect();
    v.join(",")
}
