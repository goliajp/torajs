//! Settling the taint graph into the declarations, arguments, fields
//! and returns to retype.

use std::collections::VecDeque;

use super::super::SlotKeyId;
use super::{Graph, HiddenAny, Node};
use crate::ssa::id_hash::HashSet;

impl Graph<'_> {
    /// The tainted candidates' initializers and arguments.
    pub(super) fn retyped(mut self) -> HiddenAny {
        let keys = self.keys;
        for (i, d) in self.decls.iter().enumerate() {
            let (r, w) = (Node::Read(d.key), Node::Write(d.key));
            self.edges.entry(Node::Decl(i)).or_default().push(r);
            self.edges.entry(w).or_default().push(Node::Decl(i));
        }
        let keyed: Vec<SlotKeyId> = (self.edges.values().flatten())
            .filter_map(|n| match n {
                Node::Write(k) => Some(*k),
                _ => None,
            })
            .collect();
        for k in keyed {
            let r = Node::Read(k);
            self.edges.entry(Node::Write(k)).or_default().push(r);
        }
        let fn_store_inits = self.fn_store_inits();
        let kind_seeds = self.kind_seeds();
        self.seeds.extend(kind_seeds);
        let mut tainted: HashSet<Node> = HashSet::default();
        let mut work: VecDeque<Node> = self.seeds.into_iter().collect();
        while let Some(n) = work.pop_front() {
            if tainted.insert(n.clone()) {
                work.extend(self.edges.get(&n).into_iter().flatten().cloned());
            }
        }
        let stats = std::env::var_os("TORAJS_NUM_WIDTH_STATS").is_some();
        let mut out = HiddenAny {
            escaped_values: self.escaped_values.clone(),
            ..Default::default()
        };
        for (n, v) in &self.lit_fields {
            if tainted.contains(n) {
                out.fields.insert(*v);
            }
        }
        for n in &tainted {
            match n {
                Node::Arg(e) => drop(out.args.insert(*e)),
                Node::Ret(f) | Node::RetAny(f) => drop(out.rets.insert(f.clone())),
                Node::Into(k) => out.filled.push(*k),
                _ => {}
            }
        }
        for (i, d) in self.decls.iter().enumerate() {
            if let Some(init) = d.init
                && tainted.contains(&Node::Decl(i))
            {
                // TORAJS_NUM_WIDTH_STATS=1 — one line per retyped declaration
                if stats {
                    eprintln!(
                        "[num_width] hidden-any decl: {} init {}",
                        keys.debug(d.key),
                        init.0
                    );
                }
                out.inits.insert(init);
            }
        }
        out.inits.extend(fn_store_inits);
        out
    }
}
