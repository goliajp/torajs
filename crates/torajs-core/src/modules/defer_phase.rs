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
//! the top level, as for a dynamic import candidate, and a `let` /
//! `const` / `var` initializes where its module's function runs it when
//! nothing but functions initializes at the top level ([`body_slot`]).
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

use crate::ast::{Ast, Stmt};

use super::WorkItem;
use super::dyn_body::{Collect, Deferred, DynBodies};
use super::resolve_state::ResolveState;

mod adopt;
mod foreign;
mod helper;
mod land;
mod plan;
pub(super) use land::{eval_call, land_groups, link_dyn_candidates};
pub(super) use plan::{Plan, plan};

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
    /// The groups opened once the `import()` candidates joined the
    /// worklist: a deferred request in a module only an `import()`
    /// reaches (`load_lib::pop_phased`).
    late: Vec<usize>,
    /// The candidates have joined the worklist.
    pub(super) candidates_joined: bool,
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

    /// The walk in progress is a group's that a module only an
    /// `import()` reaches opened.
    pub(super) fn walking_late(&self) -> bool {
        self.walking.is_some_and(|k| self.late.contains(&k))
    }

    /// A group's walk collected the module's body: it evaluates through
    /// its own unit, never from another walk's list.
    pub(super) fn is_waiting(&self, path: &Path) -> bool {
        self.waiting_of.contains_key(path)
    }

    /// The binding of the ordinary namespace object of `path`, a module
    /// a deferred request named.
    pub(super) fn src_of(&self, path: &Path) -> Option<&str> {
        (self.by_path.get(path)).map(|&k| self.groups[k].src.as_str())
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
pub(super) fn admit(st: &mut ResolveState, mut item: WorkItem) -> Option<WorkItem> {
    let d = &mut st.defer;
    if !item.deferred {
        d.walking = item.group;
        return Some(item);
    }
    if st.static_phase {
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
    if d.candidates_joined {
        d.late.push(k);
    }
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
/// module's [`Waiting`] body during a group's walk, or the list
/// [`DynBodies::slot`] answers for an `import()`.
pub(super) fn body_slot<'a>(
    d: &'a mut DeferState,
    dyn_bodies: &'a mut DynBodies,
    collect: Collect,
    target_path: &Path,
    (ast, lib_section): (&Ast, &[Stmt]),
) -> Option<Deferred<'a>> {
    if !matches!(collect, Collect::Waiting) {
        return dyn_bodies.slot(collect, target_path);
    }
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
    // the module's own body always waits for its unit, and so do its
    // declarations' initializations, the import-time switch on or off,
    // when the module splits: a read of the namespace from a module
    // evaluated ahead of this module's section then finds them written.
    // A class (or a second `var` of a name) stays at the module's
    // place, defined at program start, and may read a declaration
    // there, so then every initialization stays with it
    Some(Deferred {
        stmts: &mut waiting[k].body,
        inits: super::dyn_body::splits_at(ast, lib_section, true, target_path),
    })
}
