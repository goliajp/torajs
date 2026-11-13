//! Which walk of a module collects the body statements an `import()`
//! runs, and where they wait. A module the entry's static closure
//! reaches runs its body at program start; one only an `import()`
//! reaches runs it when that import is evaluated (§16.2.1.5.3) — the
//! candidate itself in its `__dyn_eval_c<k>`, a module below it in a
//! `__dyn_eval_m<j>` of its own that the candidate calls first.
//!
//! All of it hangs on one switch for the whole program,
//! [`DynBodies::enabled`]: it is on only when nothing past the static
//! closure but the entry runs more than function declarations at
//! program start — no module a side-effect clause (`import "./x"`,
//! `import {} from "./x"`) requested past it, which ran in place there,
//! and none that does not [`splits`], the candidates and the modules an
//! `import defer` group walked included, whose declarations initialize
//! there, and none such a group walked that a module only an `import()`
//! reaches requested (`DeferState::walking_late`). Such a module may
//! set state a waiting body reads, read state one sets, or print around
//! it, so moving bodies to the import reorders them against it. No
//! bound smaller than the program holds: two candidates' graphs share
//! every static module, so state passes from a module below one
//! candidate to one below another through it, and a candidate below
//! another candidate is called from that one's import. A module that
//! splits declares only functions (§16.2.1.6.4 instantiates them
//! before any body runs), single-name `let` / `const` / `var` whose
//! initialization waits with its body (`lib_walk::defer_init`) when its
//! first walk collects that body, and in a built-in module classes
//! whose definition runs no code: with the switch on nothing else runs
//! there. A module waiting for a deferred namespace read evaluates
//! through its unit (`defer_phase`) whichever of that read and an
//! `import()` reaching it comes first.
//!
//! The switch is known only once a walk is over ([`resolve`]); the
//! first takes it off and records what decides it. With it off every
//! path is the one the build before the import-time bodies took:
//! - a candidate's walk collects its declaration-free statements, any
//!   other collects nothing: no module is collected for itself, and a
//!   module walked earlier (statically, or by a side-effect clause)
//!   does not keep a candidate from collecting ([`evaluation_role`])
//! - every candidate runs the statements it collected, a side-effect
//!   clause having requested it or not ([`DynBodies::candidate_bodies`])
//! - no `__dyn_eval_m<j>` is built and no candidate calls another
//!   one's or a module's evaluation function (`splice`)
//! - a candidate's declarations initialize at program start, and its
//!   evaluation function is built as before, its memo with no
//!   re-entered state
//!
//! What still deviates with the switch on: the `splits` module doc.

use crate::ast::{Ast, Stmt};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::{resolve_state::ResolveState, static_resolution::EntrySeed};

pub(in crate::modules) mod splits;
pub(super) use splits::{Deferred, init_waits, splits_at, splits_keeping};

/// The statements that wait for an `import()`.
#[derive(Default)]
pub(super) struct DynBodies {
    /// Per dynamic-import candidate, keyed by its `__dyn_ns_c<k>` alias.
    by_candidate: HashMap<String, Vec<Stmt>>,
    /// Per module only an `import()` reaches and that is no candidate
    /// itself, in the order the walk first met them.
    by_module: Vec<(PathBuf, Vec<Stmt>)>,
    /// Every module a walk collected statements of, for a candidate or
    /// for itself: no later walk collects it as a module of its own.
    collected: HashSet<PathBuf>,
    /// Every module a side-effect clause requested, whether or not the
    /// request was walked (`repeat_request::align_and_filter`).
    side_effect_requested: HashSet<PathBuf>,
    /// Every module first walked past the static closure that runs more
    /// than functions at program start: a side-effect walk ran it in
    /// place, or it does not [`splits`]; or one an `import defer` group
    /// opened past the static closure walked.
    startup_effects: HashSet<PathBuf>,
    /// Every module a walk past the static closure has met.
    met: HashSet<PathBuf>,
    /// The walk takes the switch off from the first request.
    off: bool,
}

/// Where one walk sends its declaration-free statements.
pub(super) enum Collect {
    /// In place (an evaluating static walk) or nowhere.
    None,
    Candidate(String),
    Module,
    /// The module's own body in an `import defer` group
    /// (`defer_phase::body_slot`).
    Waiting,
}

pub(super) struct Role {
    pub(super) evaluate: bool,
    pub(super) defer_body: bool,
    pub(super) collect: Collect,
}

impl DynBodies {
    pub(super) fn new(off: bool) -> Self {
        DynBodies {
            off,
            ..Default::default()
        }
    }

    /// The switch every import-time body hangs on (module doc). It only
    /// turns off as the walk goes, so a walk that ends with it on took
    /// every decision with it on.
    pub(super) fn enabled(&self) -> bool {
        !self.off && self.startup_effects.is_empty()
    }

    /// The switch the program wants, read off a walk that took it off.
    pub(super) fn wanted(&self) -> bool {
        self.startup_effects.is_empty()
    }

    /// The list a walk with this role collects into (`LibRequest::
    /// deferred`), with the initializations of the module whose body it
    /// collects once the switch is on.
    pub(super) fn slot(&mut self, collect: Collect, path: &Path) -> Option<Deferred<'_>> {
        let inits = matches!(collect, Collect::Candidate(_) | Collect::Module) && self.enabled();
        (self.collected).extend(
            matches!(collect, Collect::Candidate(_) | Collect::Module).then(|| path.to_path_buf()),
        );
        let stmts = match collect {
            Collect::None | Collect::Waiting => return None,
            Collect::Candidate(alias) => self.by_candidate.entry(alias).or_default(),
            Collect::Module => {
                self.by_module.push((path.to_path_buf(), Vec::new()));
                &mut self.by_module.last_mut()?.1
            }
        };
        Some(Deferred { stmts, inits })
    }

    pub(super) fn note_request(&mut self, path: &Path, side_effect_only: bool) {
        if side_effect_only {
            self.side_effect_requested.insert(path.to_path_buf());
        }
    }

    /// The collected modules whose bodies wait for an `import()`, the
    /// switch on: never one a side-effect clause requested — the first
    /// such request that passed the ledger ran it in place (a
    /// side-effect walk never collects, and a collecting walk leaves no
    /// `__eval` to turn it away).
    pub(super) fn deferred_modules(&self) -> impl Iterator<Item = &(PathBuf, Vec<Stmt>)> {
        self.by_module
            .iter()
            .filter(|(p, _)| !self.side_effect_requested.contains(p))
    }

    /// The statements an `import()` collected of the module at `path`:
    /// a candidate's under its alias, any other module's under its path.
    pub(super) fn collected_body(&self, path: &Path, alias: Option<&str>) -> &[Stmt] {
        if let Some(body) = alias.and_then(|a| self.by_candidate.get(a)) {
            return body;
        }
        (self.by_module.iter())
            .find(|(p, _)| p == path)
            .map_or(&[], |(_, body)| body.as_slice())
    }

    /// Per candidate alias, the statements its evaluation function runs.
    /// With the switch on, none for one a side-effect clause requested,
    /// whose walk ran its body in place at program start (§16.2.1.5.3:
    /// evaluated once).
    pub(super) fn candidate_bodies(
        &self,
        dyn_roots: &[(PathBuf, String)],
    ) -> HashMap<String, Vec<Stmt>> {
        let mut out = self.by_candidate.clone();
        if self.enabled() {
            for (path, alias) in dyn_roots {
                if self.side_effect_requested.contains(path) {
                    out.remove(alias);
                }
            }
        }
        out
    }
}

/// Runs `walk` — the whole resolution, told whether the switch starts
/// off, answering its files and [`DynBodies::wanted`] — with it off,
/// then again from the entry as parsed with it on only when that walk
/// wants it on: a program the switch stays off for is walked once. A
/// second walk that fails fails the build; the first walk's answer is
/// the one known wrong for this program.
pub(super) fn resolve<T>(
    ast: &mut Ast,
    mut walk: impl FnMut(&mut Ast, bool) -> Result<Option<(T, bool)>, String>,
) -> Result<T, String> {
    // only an `import()` leads a walk past the static closure
    let parsed = ast.dyn_import_present.then(|| ast.clone());
    // `ended_off` holds only for a walk that started on
    let (off_files, wanted) = walk(ast, true)?.expect("a walk that starts off ends off");
    let Some(parsed) = parsed.filter(|_| wanted) else {
        return Ok(off_files);
    };
    *ast = parsed;
    Ok(walk(ast, false)?
        .expect("a walk the switch was wanted on for ends on")
        .0)
}

/// Whether a walk that started with the switch on ended with it off,
/// its paths then neither the off nor the on ones. Never, as [`resolve`]
/// starts one only after an off walk that recorded no startup effect,
/// and the on walk visits a subset of what the off walk did, in the
/// same order: a walk queues import declarations and re-export clauses
/// whatever it does with the other statements, and only a static walk
/// writes the `__eval` that keeps a later request out. The on walk may
/// visit less: a `Collect::Module` walk defers its body, so its hidden
/// declarations land, and a later request of a name one landed under
/// is dropped by `filter_request`. The argument needs this direction:
/// an input [`evaluation_role`] records an effect from that the off
/// walk never met, the on walk never meets either.
pub(super) fn ended_off(st: &ResolveState) -> bool {
    !st.dyn_bodies.off && !st.dyn_bodies.enabled()
}

/// [`super::repeat_request::evaluation_role`] plus the walk that
/// collects a body for an `import()`. A candidate that is the entry
/// itself has no body to run at its import: the entry IS the program,
/// already evaluating (§16.2.1.5.3).
///
/// Every walk past the static closure first records whether its module
/// runs more than functions at program start
/// (`DynBodies::startup_effects`). With the switch off, a candidate's
/// walk collects its statements and no other walk does. With it on, a
/// module first met once the static closure drained, that no candidate
/// names, no walk collected before and no `import defer` group holds,
/// collects on its first non-side-effect walk when [`splits_at`] holds,
/// and writes no `__eval`; a side-effect walk of one turns the switch
/// off. A candidate's walk does not collect a module an earlier walk
/// collected as its own, but calls that one's evaluation function
/// (`splice::candidate_deps`). A walk of an `import defer` group
/// (`deferred_group`) collects the module's own body on its first walk,
/// the switch on or off.
// the request fields plus the resolver state
#[allow(clippy::too_many_arguments)]
pub(super) fn evaluation_role(
    st: &mut ResolveState,
    ast: &Ast,
    lib_section: &[Stmt],
    target_path: &Path,
    entry_seed: &EntrySeed,
    side_effect_only: bool,
    namespace_alias: &Option<String>,
    deferred_group: bool,
) -> Role {
    let dyn_candidate =
        super::repeat_request::candidate_alias(st, entry_seed, namespace_alias, target_path)
            .is_some();
    let (evaluate, defer_body) = super::repeat_request::evaluation_role(
        &mut st.injected_names,
        target_path,
        entry_seed.entry_path.as_deref(),
        side_effect_only,
        st.static_phase,
        dyn_candidate,
        deferred_group,
    );
    if st.static_phase {
        st.runs_at_startup.insert(target_path.to_path_buf());
    }
    // a system call: only the walks past the static closure ask
    let is_entry = !st.static_phase && target_path.canonicalize().ok() == entry_seed.entry_path;
    let on = collect_on(
        st,
        target_path,
        entry_seed,
        namespace_alias,
        dyn_candidate,
        deferred_group,
        defer_body,
        is_entry,
    );
    // only the walk that collects the body, the first of the module past
    // the static closure, lands declarations whose initialization waits
    // with it; a later walk may land a binding that reads one at program
    // start (`bind_repeat_decls`), so it splits only around functions
    let first_met = !st.static_phase && st.dyn_bodies.met.insert(target_path.to_path_buf());
    let inits_wait = first_met && !matches!(on, Collect::None);
    // already in: a static module
    if !st.static_phase
        && !st.runs_at_startup.contains(target_path)
        && (side_effect_only
            || st.defer.walking_late()
            || !splits_at(ast, lib_section, inits_wait, target_path))
        && !is_entry
    {
        st.dyn_bodies
            .startup_effects
            .insert(target_path.to_path_buf());
    }
    let collect = if deferred_group || st.dyn_bodies.enabled() {
        on
    } else if defer_body && !is_entry {
        namespace_alias
            .clone()
            .map_or(Collect::None, Collect::Candidate)
    } else {
        Collect::None
    };
    let defer_body = defer_body || matches!(collect, Collect::Module);
    Role {
        evaluate,
        defer_body,
        collect,
    }
}

/// Where a walk's statements go with the switch on ([`evaluation_role`]).
// the request fields plus the resolver state
#[allow(clippy::too_many_arguments)]
fn collect_on(
    st: &ResolveState,
    target_path: &Path,
    entry_seed: &EntrySeed,
    namespace_alias: &Option<String>,
    dyn_candidate: bool,
    deferred_group: bool,
    defer_body: bool,
    is_entry: bool,
) -> Collect {
    let bodies = &st.dyn_bodies;
    if deferred_group {
        if defer_body {
            Collect::Waiting
        } else {
            Collect::None
        }
    // a static side-effect walk already ran it (its ledger holds `__se`,
    // not `__eval`)
    } else if defer_body
        && !st.runs_at_startup.contains(target_path)
        && !bodies.by_module.iter().any(|(p, _)| p == target_path)
        && !is_entry
    {
        namespace_alias
            .clone()
            .map_or(Collect::None, Collect::Candidate)
    } else if !st.static_phase
        && !dyn_candidate
        && !st.runs_at_startup.contains(target_path)
        && !entry_seed.dyn_roots.iter().any(|(p, _)| p == target_path)
        && !bodies.collected.contains(target_path)
        && !st.defer.is_waiting(target_path)
        && !is_entry
    {
        Collect::Module
    } else {
        Collect::None
    }
}
