//! Whether a program gets User Timing ([`super::super::performance_timing_src`])
//! and the names its entry classes are declared as.
//!
//! The part comes with the `performance` object for a program that
//! spells one of its members (as a member or a string, the ways a read
//! of one is written), and with a free read of an entry class's name
//! (or `globalThis.<name>`) whether or not the object is read. A
//! program that declares one of the class names keeps its own, and the
//! injected class takes a hidden name.

use super::super::super::{Ast, Expr, toplevel_binds};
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

/// The three entry classes, each with the name it is declared as.
pub(super) struct Timing {
    classes: [(&'static str, &'static str, bool); 3],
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
            binding(ast, ENTRY, "__PerformanceEntry"),
            binding(ast, MARK, "__PerformanceMark"),
            binding(ast, MEASURE, "__PerformanceMeasure"),
        ],
    })
}

/// (placeholder, declared name, whether the program declares the name)
fn binding(
    ast: &Ast,
    name: &'static str,
    hidden: &'static str,
) -> (&'static str, &'static str, bool) {
    let own = toplevel_binds(ast, name) || super::super::declares_class(ast, name);
    let placeholder = match name {
        ENTRY => "$ENTRY",
        MARK => "$MARK",
        _ => "$MEASURE",
    };
    (placeholder, if own { hidden } else { name }, own)
}

impl Timing {
    /// `base` (the `performance` object's source) with the members in
    /// place of its `$TIMING`, followed by the entry classes.
    pub(super) fn source(&self, ast: &Ast, base: &str) -> String {
        let mut src = base.replace("$TIMING", MEMBERS_SRC) + SRC;
        for (placeholder, class, _) in &self.classes {
            src = src.replace(placeholder, class);
        }
        for (_, class, own) in &self.classes {
            if !own {
                src = super::super::with_global_property(ast, &src, class);
            }
        }
        src
    }
}
