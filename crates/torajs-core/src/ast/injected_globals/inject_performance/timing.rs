//! Whether a program gets User Timing ([`super::super::performance_timing_src`])
//! and the names its entry classes are declared as.
//!
//! The part comes with the `performance` object for a program that
//! spells one of its members (as a member or a string, the ways a read
//! of one is written), and with a free read of an entry class's name
//! (or `globalThis.<name>`) whether or not the object is read. A
//! program that declares one of the class names keeps its own, and the
//! injected class takes a hidden name.

use super::super::super::{Ast, Expr};
use super::super::hidden_names::Binding;
use super::super::performance_timing_src::{MEMBERS_SRC, SRC};

pub(in super::super) const ENTRY: &str = "PerformanceEntry";
pub(in super::super) const MARK: &str = "PerformanceMark";
pub(in super::super) const MEASURE: &str = "PerformanceMeasure";

/// The `performance` members the part adds.
const MEMBERS: [&str; 7] = [
    "mark",
    "measure",
    "clearMarks",
    "clearMeasures",
    "getEntries",
    "getEntriesByType",
    "getEntriesByName",
];

/// The three entry classes, each with its placeholder and the name it
/// is declared as.
pub(super) struct Timing {
    classes: [(&'static str, Binding); 3],
}

/// `Some` when the program gets the part; `object` is whether the
/// `performance` object is injected.
pub(super) fn wanted(ast: &Ast, object: bool) -> Option<Timing> {
    let member = object
        && ast.exprs.iter().any(|e| match e {
            Expr::Member { name, .. } | Expr::OptChain { name, .. } => {
                MEMBERS.contains(&name.as_str())
            }
            Expr::String(s) => MEMBERS.iter().any(|m| *s == *m),
            _ => false,
        });
    let named = [ENTRY, MARK, MEASURE]
        .iter()
        .any(|n| super::super::read_free(ast, n));
    (member || named).then(|| Timing {
        classes: [
            ("$ENTRY", Binding::of(ast, ENTRY)),
            ("$MARK", Binding::of(ast, MARK)),
            ("$MEASURE", Binding::of(ast, MEASURE)),
        ],
    })
}

impl Timing {
    /// `base` (the `performance` object's source) with the members in
    /// place of its `$TIMING`, followed by the entry classes.
    pub(super) fn source(&self, ast: &Ast, base: &str) -> String {
        let mut src = base.replace("$TIMING", MEMBERS_SRC) + SRC;
        for (placeholder, b) in &self.classes {
            src = src.replace(placeholder, b.class);
        }
        for (_, b) in &self.classes {
            src = b.on_global(ast, &src);
        }
        src
    }
}
