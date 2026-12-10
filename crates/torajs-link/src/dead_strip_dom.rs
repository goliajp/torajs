//! Dominator report of the dead-strip closure, under
//! `TORAJS_LINK_DEADSTRIP_DOM` (read only when the
//! `TORAJS_LINK_DEADSTRIP_DIAG` report runs). The why-live chain keeps
//! one recorded edge per atom and so under-tells a redundant graph;
//! this takes every edge between live atoms, hangs every root off one
//! virtual root, and computes each live atom's immediate dominator
//! (Cooper, Harvey and Kennedy's iterative algorithm). A child of the
//! virtual root that is itself a root is an entry: its dominator
//! subtree is what removing that entry frees, and the subtrees of
//! different children are disjoint. A child that is not a root holds
//! bytes several entries share. A live atom the virtual root does not
//! reach is counted apart. Diagnostic only: zero effect on emitted
//! bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::archive_link_extra_syms::ExtraDefined;
use crate::archives_merge::{MergedArchives, RequiredMembers, reloc_target_name};
use crate::dead_strip_dom_tree::{UNREACHED, dominators, subtree_bytes};
use crate::dead_strip_reach::{Node, Pred, ReachResult, trim16};
use crate::dead_strip_reach_resolve::node_for_global_name;
use crate::dead_strip_who::live_edges;
use crate::link_config::LinkConfig;

/// The report is asked for.
pub(crate) fn wanted() -> bool {
    std::env::var_os("TORAJS_LINK_DEADSTRIP_DOM").is_some()
}

/// The live graph: node 0 is the virtual root, every other node a live
/// atom or a section made live whole.
struct Graph {
    nodes: Vec<Option<Node>>,
    bytes: Vec<u64>,
    succ: Vec<Vec<u32>>,
    /// Nodes the virtual root points at, and whether a user fn seeded each.
    roots: BTreeMap<u32, bool>,
}

/// Render the report for closure `r`. `r.preds` must hold the roots'
/// records (the closure ran with `record_preds`).
#[cold]
#[inline(never)]
pub(crate) fn render<F>(
    cfg: &LinkConfig<F>,
    merged: &MergedArchives<'_>,
    required: &RequiredMembers,
    extra_defined_syms: &ExtraDefined,
    r: &ReachResult<'_>,
) -> String {
    let g = live_graph(cfg, merged, required, extra_defined_syms, r);
    let idom = dominators(&g.succ);
    let sub = subtree_bytes(&g.succ, &idom, &g.bytes);
    let fns = user_fns_by_root(cfg, merged, required, extra_defined_syms, r);
    let label = Labeler::new(r);
    let name = |i: u32| g.nodes[i as usize].map_or("ROOT".into(), |n| label.of(n));
    let mut out = String::new();
    let (mut entries, mut shared, mut unreached) = ((0u64, 0usize), (0u64, 0usize), (0u64, 0usize));
    let mut rows: Vec<(u64, String)> = Vec::new();
    for i in 1..g.nodes.len() as u32 {
        let (b, s) = (g.bytes[i as usize], sub[i as usize]);
        match idom[i as usize] {
            UNREACHED => {
                (unreached.0, unreached.1) = (unreached.0 + b, unreached.1 + 1);
                rows.push((b, format!("unreachable {b} {}", name(i))));
            }
            0 => match g.roots.get(&i) {
                Some(&user) => {
                    (entries.0, entries.1) = (entries.0 + s, entries.1 + 1);
                    let node = g.nodes[i as usize].expect("a root is a graph node");
                    let f = fns.get(&node).map(Vec::as_slice).unwrap_or_default();
                    let kind = if user { "user" } else { "flag" };
                    let first: Vec<&str> = f.iter().take(3).map(String::as_str).collect();
                    let line = format!(
                        "entry {s} {kind} {} fns={} {}",
                        name(i),
                        f.len(),
                        first.join(" ")
                    );
                    rows.push((s, line.trim_end().into()));
                }
                None => {
                    (shared.0, shared.1) = (shared.0 + s, shared.1 + 1);
                    rows.push((s, format!("shared {s} {}", name(i))));
                }
            },
            _ => {}
        }
    }
    let live: u64 = g.bytes.iter().sum();
    let ok = entries.0 + shared.0 + unreached.0 == live;
    let _ = writeln!(
        out,
        "[deadstrip-dom] nodes={} live_bytes={live} roots={} entries={} entry_bytes={} shared={} \
         shared_bytes={} unreachable={} unreachable_bytes={} sum={}",
        g.nodes.len() - 1,
        g.roots.len(),
        entries.1,
        entries.0,
        shared.1,
        shared.0,
        unreached.1,
        unreached.0,
        if ok { "equal" } else { "MISMATCH" },
    );
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (_, line) in &rows {
        let _ = writeln!(out, "[deadstrip-dom] {line}");
    }
    for i in 1..g.nodes.len() as u32 {
        let d = idom[i as usize];
        if d != UNREACHED && matches!(g.nodes[i as usize], Some(Node::Atom { .. })) {
            let b = g.bytes[i as usize];
            let _ = writeln!(out, "[deadstrip-dom] idom {b} {} <- {}", name(i), name(d));
        }
    }
    out
}

/// Every live atom and whole-live section of `r`, each live atom's
/// out-edges to live nodes, a whole section's edges to its atoms, and
/// the virtual root's edges to the nodes the closure seeded.
fn live_graph<F>(
    cfg: &LinkConfig<F>,
    merged: &MergedArchives<'_>,
    required: &RequiredMembers,
    extra_defined_syms: &ExtraDefined,
    r: &ReachResult<'_>,
) -> Graph {
    let mut g = Graph {
        nodes: vec![None],
        bytes: vec![0],
        succ: vec![Vec::new()],
        roots: BTreeMap::new(),
    };
    let mut ids: BTreeMap<Node, u32> = BTreeMap::new();
    let mut add = |g: &mut Graph, node: Node, b: u64| {
        ids.insert(node, g.nodes.len() as u32);
        g.nodes.push(Some(node));
        g.bytes.push(b);
        g.succ.push(Vec::new());
    };
    for (&key, m) in &r.members {
        for (si, sa) in m.sections().enumerate() {
            let sect = (si + 1) as u8;
            if sa.all_live {
                add(&mut g, Node::AllSect { key, sect }, 0);
            }
            for (atom, (&(s, e), &live)) in sa.atoms.iter().zip(sa.live).enumerate() {
                if live {
                    add(&mut g, Node::Atom { key, sect, atom }, e - s);
                }
            }
        }
    }
    for (&node, &id) in &ids {
        if let Node::AllSect { key, sect } = node {
            let n = r.members[&key].sects[sect as usize - 1].atoms.len();
            let atoms = (0..n).filter_map(|atom| ids.get(&Node::Atom { key, sect, atom }));
            g.succ[id as usize].extend(atoms);
        }
    }
    let mut pairs = BTreeSet::new();
    live_edges(cfg, merged, required, extra_defined_syms, r, |src, tgt| {
        if let (Some(&a), Some(&b)) = (ids.get(&src), ids.get(&tgt))
            && a != b
        {
            pairs.insert((a, b));
        }
    });
    for (a, b) in pairs {
        g.succ[a as usize].push(b);
    }
    for (node, pred) in &r.preds {
        let user = match pred {
            Pred::UserFn(_) => true,
            Pred::FlagRoot => false,
            Pred::Node(_) => continue,
        };
        if let Some(&id) = ids.get(node) {
            g.roots.insert(id, user);
            g.succ[0].push(id);
        }
    }
    g
}

/// The user fns whose relocs name each root a user-fn reloc seeds, in
/// fn order, each fn once.
fn user_fns_by_root<F>(
    cfg: &LinkConfig<F>,
    merged: &MergedArchives<'_>,
    required: &RequiredMembers,
    extra_defined_syms: &ExtraDefined,
    r: &ReachResult<'_>,
) -> BTreeMap<Node, Vec<String>> {
    let defined_in_user = extra_defined_syms.with_user_fns(&cfg.funcs);
    let mut by_root: BTreeMap<Node, Vec<String>> = BTreeMap::new();
    for f in &cfg.funcs {
        let mut seen = BTreeSet::new();
        for rel in &f.relocs {
            let Some(name) = reloc_target_name(&rel.kind) else {
                continue;
            };
            if defined_in_user.contains(name) || required.dyld_imports.contains_key(name) {
                continue;
            }
            if let Some(node) = node_for_global_name(name, merged, &r.members)
                && seen.insert(node)
            {
                by_root.entry(node).or_default().push(f.name.to_string());
            }
        }
    }
    by_root
}

/// A member's key and a section ordinal of it.
type SectKey = ((usize, usize), u8);

/// Node labels as `member:section:symbol`, the symbol the defined one
/// at or last before the atom's start (`+gap` when none), the same
/// choice as the why-live and who-census labels.
struct Labeler<'r> {
    r: &'r ReachResult<'r>,
    /// Per member and section ordinal: defined symbols by address.
    syms: BTreeMap<SectKey, Vec<(u64, &'r str)>>,
}

impl<'r> Labeler<'r> {
    fn new(r: &'r ReachResult<'r>) -> Self {
        let mut syms: BTreeMap<_, Vec<(u64, &str)>> = BTreeMap::new();
        for (&key, m) in &r.members {
            for e in m.nlist.iter().filter(|e| e.n_type & 0x0e == 0x0e) {
                let at = syms.entry((key, e.n_sect)).or_default();
                at.push((e.n_value, e.name_str()));
            }
        }
        // stable: among equal addresses the last row wins, as in
        // `max_by_key` over the table
        syms.values_mut().for_each(|v| v.sort_by_key(|s| s.0));
        Labeler { r, syms }
    }

    fn of(&self, node: Node) -> String {
        let (key, sect, atom) = match node {
            Node::Atom { key, sect, atom } => (key, sect, Some(atom)),
            Node::AllSect { key, sect } => (key, sect, None),
        };
        let m = &self.r.members[&key];
        let sa = &m.sects[sect as usize - 1];
        let sname = String::from_utf8_lossy(trim16(&sa.sectname));
        let Some(a) = atom else {
            return format!("{}:{sname}:*", m.member_name);
        };
        let start = sa.atoms[a].0;
        let rows = self
            .syms
            .get(&(key, sect))
            .map(Vec::as_slice)
            .unwrap_or_default();
        let k = rows.partition_point(|s| s.0 <= start);
        let sym = k.checked_sub(1).map_or("+gap", |k| rows[k].1);
        format!("{}:{sname}:{sym}", m.member_name)
    }
}
