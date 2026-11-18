//! Which expressions of the mono program each clone the pass appends
//! owns, and which generic specializations the program reaches.
//!
//! A clone's expressions are allocated while it is emitted and checked,
//! and nothing else allocates in between, so each clone owns one run of
//! arena indices. A specialization is needed when a call the program
//! lowers reaches it: a call outside every generic specialization (the
//! program, an any-widened clone, a kept construct face, a shell twin)
//! is a root, a call inside one is an edge from it, and the vtable
//! seeds add the methods a factory instance or a plain heir dispatches
//! to. The all-`any` instances minted ahead of any call are needed only
//! when one of those reaches them.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::ast::ExprId;

/// What emitted a clone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Source {
    /// a generic specialization (`process_one_generic`)
    Generic,
    /// an any-widened clone (`emit_widened_spec`)
    Widen,
    /// the construct face of a function expression reading `new.target`
    CtorFace,
}

#[derive(Clone, Debug)]
pub(crate) struct Span {
    pub(crate) name: String,
    pub(crate) exprs: Range<u32>,
    pub(crate) source: Source,
}

/// What the pass records while it runs.
#[derive(Default)]
pub(crate) struct SpecGraph {
    spans: Vec<Span>,
    roots: Vec<String>,
    edges: Vec<(String, String)>,
    /// construct faces whose clone was taken back
    dropped: Vec<Span>,
}

impl SpecGraph {
    pub(crate) fn span(&mut self, name: &str, source: Source, from: usize, to: usize) {
        self.spans.push(Span {
            name: name.to_string(),
            exprs: from as u32..to as u32,
            source,
        });
    }

    pub(crate) fn roots(&mut self, names: impl IntoIterator<Item = String>) {
        self.roots.extend(names);
    }

    pub(crate) fn edges(&mut self, from: &str, to: impl IntoIterator<Item = String>) {
        self.edges
            .extend(to.into_iter().map(|t| (from.to_string(), t)));
    }

    /// Take back the span recorded last, a construct face not kept.
    pub(crate) fn drop_last(&mut self) {
        self.dropped.extend(self.spans.pop());
    }

    /// The clones kept and the specializations needed, the generic calls
    /// resolved as `call_retargets` holds them when the pass is done.
    pub(crate) fn settle(self, call_retargets: &HashMap<ExprId, String>) -> SpecSpans {
        // a face taken back is not lowered, nor are the calls in it
        let (dropped, mut spans) = (self.dropped, self.spans);
        spans.sort_by_key(|s| s.exprs.start);
        let mut roots = self.roots;
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        for (from, to) in self.edges {
            out.entry(from).or_default().push(to);
        }
        let mut calls: Vec<(&ExprId, &String)> = call_retargets.iter().collect();
        calls.sort_by_key(|(e, _)| e.0);
        for (eid, to) in calls {
            match owner(&spans, eid.0) {
                Some(s) if s.source == Source::Generic => {
                    out.entry(s.name.clone()).or_default().push(to.clone())
                }
                _ if dropped.iter().any(|s| s.exprs.contains(&eid.0)) => {}
                _ => roots.push(to.clone()),
            }
        }
        let mut needed: HashSet<String> = HashSet::new();
        while let Some(n) = roots.pop() {
            if needed.insert(n.clone()) {
                roots.extend(out.get(&n).into_iter().flatten().cloned());
            }
        }
        SpecSpans { spans, needed }
    }
}

/// The clone that owns expression `i`.
fn owner(spans: &[Span], i: u32) -> Option<&Span> {
    let at = spans.partition_point(|s| s.exprs.start <= i);
    spans[..at].last().filter(|s| s.exprs.contains(&i))
}

/// The clones the mono program holds, and the generic specializations
/// a call the program lowers reaches.
#[derive(Default)]
pub struct SpecSpans {
    spans: Vec<Span>,
    needed: HashSet<String>,
}

impl SpecSpans {
    /// The expressions of the clones `count` takes.
    pub(crate) fn exprs<'a>(
        &'a self,
        count: impl Fn(&Span) -> bool + 'a,
    ) -> impl Iterator<Item = ExprId> + 'a {
        (self.spans.iter())
            .filter(move |s| count(s))
            .flat_map(|s| s.exprs.clone().map(ExprId))
    }

    pub(crate) fn needed(&self, name: &str) -> bool {
        self.needed.contains(name)
    }

    /// The clone that owns expression `e`.
    pub(crate) fn owner(&self, e: ExprId) -> Option<&Span> {
        owner(&self.spans, e.0)
    }
}
