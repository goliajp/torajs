//! Which step of today's pipeline gave a slot its closure repr. Two
//! records, both read beside the shadow answers:
//!
//! - `why <step> <kind> <fn> <name or index> <init>`: a function-typed
//!   parameter, return or let whose annotation reads as a closure cell
//!   after `step` and did not before it. Steps are named by the pass
//!   that runs right after the change, so a step covers every pass
//!   since the previous one.
//! - `mark <stage> param|ret <fn> <index>` and `held <stage> <name>`:
//!   the stage of the closure-param tag pass that first marked a
//!   parameter or return, or first counted a name as holding a cell.

use super::{ann_repr, emit, on, scopes::bodies};
use crate::ast::{Ast, Stmt};
use crate::ast_closure_param_tag::push_child_stmts;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

type Key = (&'static str, String, String, String);

thread_local! {
    static LAST: RefCell<Option<HashMap<Key, bool>>> = const { RefCell::new(None) };
}

fn snapshot(ast: &Ast) -> HashMap<Key, bool> {
    let mut out = HashMap::new();
    for (f, body, params) in bodies(ast) {
        for (i, p) in params.iter().enumerate() {
            if let Some(c) = ann_repr(p.type_ann.as_deref()) {
                out.insert(("param", f.into(), i.to_string(), "-".into()), c);
            }
        }
        let mut stack: Vec<&Stmt> = body.iter().collect();
        while let Some(s) = stack.pop() {
            match s {
                Stmt::FnDecl {
                    name, return_type, ..
                } => {
                    if let Some(c) = ann_repr(return_type.as_deref()) {
                        out.insert(("ret", name.clone(), "-".into(), "-".into()), c);
                    }
                    continue;
                }
                Stmt::LetDecl {
                    name,
                    type_ann,
                    init,
                    ..
                } => {
                    if let Some(c) = ann_repr(type_ann.as_deref()) {
                        let at = init.0.to_string();
                        out.insert(("let", f.into(), name.clone(), at), c);
                    }
                }
                _ => {}
            }
            push_child_stmts(s, &mut stack);
        }
    }
    out
}

/// Close the step that ends here: print each slot that reads as a
/// closure cell now and did not at the previous step (or did not
/// exist), then remember the annotations as they stand.
pub(crate) fn step(ast: &Ast, name: &str) {
    if !on() {
        return;
    }
    let now = snapshot(ast);
    LAST.with(|last| {
        let mut last = last.borrow_mut();
        for (k, c) in &now {
            let before = last.as_ref().map(|l| l.get(k).copied());
            let fresh = match before {
                None => *c,
                Some(b) => *c && b != Some(true),
            };
            if fresh {
                let step = if before.is_none() { "start" } else { name };
                emit(&["why", step, k.0, &k.1, &k.2, &k.3]);
            }
        }
        *last = Some(now);
    });
}

/// A label for a lowering decision that made a slot a closure cell
/// (the annotation said otherwise).
pub(crate) fn lowered(step: &str, kind: &str, f: &str, which: &str, at: &str) {
    if on() {
        emit(&["why", step, kind, f, which, at]);
    }
}

/// The stages of the closure-param tag pass, each noted after it ran:
/// the marks and names it added first.
#[derive(Default)]
pub(crate) struct Prov {
    marked: HashSet<(String, usize)>,
    rets: HashSet<String>,
    held: HashSet<String>,
}

impl Prov {
    pub(crate) fn marks(&mut self, stage: &str, marked: &HashSet<(String, usize)>) {
        self.note(stage, marked, &HashSet::new(), &HashSet::new());
    }

    pub(crate) fn names(&mut self, stage: &str, held: &HashSet<String>) {
        self.note(stage, &HashSet::new(), &HashSet::new(), held);
    }

    pub(crate) fn note(
        &mut self,
        stage: &str,
        marked: &HashSet<(String, usize)>,
        rets: &HashSet<String>,
        held: &HashSet<String>,
    ) {
        if !on() {
            return;
        }
        for m in marked {
            if self.marked.insert(m.clone()) {
                emit(&["mark", stage, "param", &m.0, &m.1.to_string()]);
            }
        }
        for r in rets {
            if self.rets.insert(r.clone()) {
                emit(&["mark", stage, "ret", r, "-"]);
            }
        }
        for h in held {
            if self.held.insert(h.clone()) {
                emit(&["held", stage, h]);
            }
        }
    }
}
