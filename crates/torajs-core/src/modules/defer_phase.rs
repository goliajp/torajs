//! `import defer * as ns from "m"` (import-defer proposal): m loads and
//! links with its importer, and its body runs at the first string-keyed
//! read of the deferred namespace object (proposal §10.4.6.14
//! GetModuleExportsList → §16.2.1.4.1 EvaluateModuleSync).
//!
//! A deferred request waits until the entry's static closure has been
//! walked, so every module that some eager request reaches has already
//! claimed its body for program start (§16.2.1.5.3.1 InnerModuleEvaluation
//! only skips the deferred edge), and the `import()` candidates wait until
//! the deferred requests have been walked. Each module first named by a
//! deferred request opens a [`Group`], its deferred namespace object. The
//! walks of that module and of the modules it requests eagerly collect
//! each module's evaluation statements as a [`Waiting`] module: each one
//! is evaluated once, by its own function, after the waiting modules it
//! requests ([`plan`] and [`land_groups`]). Declarations still land at
//! the top level, as for a dynamic import candidate.
//!
//! The namespace object is a proxy over a non-extensible, null-prototype
//! target holding the export keys and `@@toStringTag` "Deferred Module"
//! (§10.4.6.12 steps 9.3–9.4): a symbol key or `"then"`
//! (§10.4.6.13 IsSymbolLikeNamespaceKey) answers from the target without
//! evaluating; any other key evaluates the module (a TypeError when it is
//! not ready for synchronous execution, the stored error once it threw)
//! and answers from the module's ordinary namespace object. `[[Set]]` is
//! false (§10.4.6.9); `[[GetPrototypeOf]]`, `[[SetPrototypeOf]]`,
//! `[[IsExtensible]]` and `[[PreventExtensions]]` are the target's own.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

use crate::ast::Stmt;

use super::WorkItem;
use super::resolve_state::ResolveState;

mod helper;
mod land;
mod plan;
pub(super) use land::{land_groups, link_dyn_candidates};
pub(super) use plan::plan;

/// One module named by a deferred request: its deferred namespace object.
pub(super) struct Group {
    root: PathBuf,
    /// The alias the module's ordinary namespace object is walked under.
    src: String,
    /// The importers' bindings of the deferred namespace.
    aliases: Vec<String>,
}

/// A module whose body a group's walk collected: it evaluates when a
/// deferred namespace that reaches it is read, or at its `import()`.
pub(super) struct Waiting {
    path: PathBuf,
    /// Its evaluation statements, in source order.
    body: Vec<Stmt>,
}

#[derive(Default)]
pub(super) struct DeferState {
    /// Deferred requests met while the static closure is still walking.
    pub(super) held: VecDeque<WorkItem>,
    groups: Vec<Group>,
    by_path: HashMap<PathBuf, usize>,
    /// The group of the walk in progress.
    pub(super) walking: Option<usize>,
    waiting: Vec<Waiting>,
    waiting_of: HashMap<PathBuf, usize>,
    /// The modules whose body an `import()` candidate collected (one
    /// only an `import()` reached before a deferred request did), with
    /// the candidate's namespace alias.
    pub(super) dyn_owned: HashMap<PathBuf, String>,
}

impl DeferState {
    pub(super) fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// Every importer binding of a deferred namespace.
    pub(super) fn aliases(&self) -> impl Iterator<Item = String> + '_ {
        self.groups.iter().flat_map(|g| g.aliases.iter().cloned())
    }
}

/// Takes a popped request: a deferred one is held back during the
/// static phase, joins the group already open for its module (one
/// deferred namespace object per module), or opens a group and walks
/// the module under the group's namespace alias.
pub(super) fn admit(
    st: &mut ResolveState,
    mut item: WorkItem,
    static_phase: bool,
) -> Option<WorkItem> {
    let d = &mut st.defer;
    if !item.deferred {
        d.walking = item.group;
        return Some(item);
    }
    if static_phase {
        d.held.push_back(item);
        return None;
    }
    let alias = item
        .namespace_alias
        .take()
        .expect("an import defer request is a namespace import");
    if let Some(&k) = d.by_path.get(&item.path) {
        // a module walked twice queues its deferred clauses twice
        if !d.groups[k].aliases.contains(&alias) {
            d.groups[k].aliases.push(alias);
        }
        return None;
    }
    let k = d.groups.len();
    let src = format!("__defer_src_{k}");
    d.groups.push(Group {
        root: item.path.clone(),
        src: src.clone(),
        aliases: vec![alias],
    });
    d.by_path.insert(item.path.clone(), k);
    d.walking = Some(k);
    item.namespace_alias = Some(src);
    item.group = Some(k);
    Some(item)
}

/// The requests a group's walk queued eagerly wait with it.
pub(super) fn join_walk_group(d: &DeferState, work: &mut VecDeque<WorkItem>, mark: usize) {
    let Some(k) = d.walking else { return };
    for w in work.iter_mut().skip(mark) {
        if !w.deferred && w.group.is_none() {
            w.group = Some(k);
        }
    }
}

/// Where a walk's evaluation statements go instead of program start: the
/// module's [`Waiting`] body during a group's walk, or a dynamic-import
/// candidate's (keyed by its alias). A candidate that is the entry itself
/// has no body to run at its import: the entry IS the program, already
/// evaluating (§16.2.1.5.3 — an `import()` of a module in that status
/// hands back its namespace without a second evaluation).
pub(super) fn body_slot<'a>(
    d: &'a mut DeferState,
    dyn_bodies: &'a mut HashMap<String, Vec<Stmt>>,
    namespace_alias: &Option<String>,
    defer_body: bool,
    target_path: &Path,
    entry_path: &Option<PathBuf>,
) -> Option<&'a mut Vec<Stmt>> {
    if !defer_body {
        return None;
    }
    if d.walking.is_some() {
        let DeferState {
            waiting,
            waiting_of,
            ..
        } = d;
        let k = *waiting_of
            .entry(target_path.to_path_buf())
            .or_insert_with(|| {
                waiting.push(Waiting {
                    path: target_path.to_path_buf(),
                    body: Vec::new(),
                });
                waiting.len() - 1
            });
        return Some(&mut waiting[k].body);
    }
    namespace_alias
        .as_ref()
        .filter(|_| target_path.canonicalize().ok() != *entry_path)
        .map(|a| dyn_bodies.entry(a.clone()).or_default())
}
