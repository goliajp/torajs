//! One request on the resolver's worklist: which module, and what the
//! requester wants from it. The constructors name the request shapes a
//! walk queues; the fields are what [`super::resolve_imports`] reads
//! back when it pops the request.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use super::NamedImport;

pub(super) struct WorkItem {
    /// Canonicalized absolute path of the module to load.
    pub(super) path: PathBuf,
    /// The named imports that drove the request.
    pub(super) named: Vec<NamedImport>,
    /// `Some(x)` when the importer wrote `import x from "./y"`; the
    /// lib's `export default <expr>` resolves to a synthetic
    /// `let x = <expr>`.
    pub(super) default_alias: Option<String>,
    /// Bare `import "./y"`: the lib's full top-level statement list
    /// injects in source order regardless of `export` wrapping.
    pub(super) side_effect_only: bool,
    /// `Some(M)` when the importer wrote `import * as M from "./y"`;
    /// the lib's full export list materializes as a synthetic
    /// `let M = { name1: name1, … }` after the named decls inject.
    pub(super) namespace_alias: Option<String>,
    /// An `export * from "m"` pour into an existing namespace
    /// accumulator: §16.2.3 star forwarding excludes `default`, so the
    /// ns `default`-field synthesis must skip these walks (a DIRECT
    /// namespace request and `export * as ns` both carry the module's
    /// own default and stay false).
    pub(super) ns_star_feed: bool,
    /// Reached only through `import type` / `export type … from`: the
    /// module is not requested for evaluation, but its exported type
    /// declarations must reach the checker (see `types_lane`).
    pub(super) types_only: bool,
    /// The module that requested it, once the walk that queued it ends
    /// (`stamp_from`).
    pub(super) from: Option<Requester>,
    /// `import defer * as ns`: the module loads and links with the
    /// importer, and evaluates when its deferred namespace is first
    /// read (see `defer_phase`).
    pub(super) deferred: bool,
    /// The deferred namespace whose evaluation runs this module's body:
    /// the module a deferred request named, or one it requests eagerly
    /// (`defer_phase::Group`).
    pub(super) group: Option<usize>,
}

/// What a request's declaration reading needs of the module that queued
/// it: the directory its specifiers resolve from, and whether it is
/// JavaScript, whose imports tsc reads no declaration for.
#[derive(Clone)]
pub(super) struct Requester {
    pub(super) dir: PathBuf,
    pub(super) javascript: bool,
    /// whether `dir` is its own real path: the directory of a module,
    /// whose path the resolver canonicalized
    pub(super) real: bool,
}

impl Requester {
    /// The module at `path`; its directory is `dir` when it has none.
    pub(super) fn of(path: &Path, dir: &Path) -> Self {
        Requester {
            dir: path.parent().unwrap_or(dir).to_path_buf(),
            javascript: super::declaration::is_javascript(path),
            real: path.parent().is_some(),
        }
    }
}

/// Stamp the requests queued since the last stamp, the unstamped tail
/// of `work` (requests only join at the back), with the module `by`
/// that queued them.
pub(super) fn stamp_from(work: &mut VecDeque<WorkItem>, by: &Requester) {
    for w in work.iter_mut().rev().take_while(|w| w.from.is_none()) {
        w.from = Some(by.clone());
    }
}

impl WorkItem {
    /// An import clause as written: side-effect-only when it binds
    /// nothing.
    pub(super) fn clause(
        path: PathBuf,
        named: Vec<NamedImport>,
        default_alias: Option<String>,
        namespace_alias: Option<String>,
    ) -> Self {
        let side_effect_only =
            named.is_empty() && default_alias.is_none() && namespace_alias.is_none();
        WorkItem {
            path,
            named,
            default_alias,
            side_effect_only,
            namespace_alias,
            ns_star_feed: false,
            types_only: false,
            from: None,
            deferred: false,
            group: None,
        }
    }

    pub(super) fn named(path: PathBuf, named: Vec<NamedImport>) -> Self {
        Self::clause(path, named, None, None)
    }

    pub(super) fn default(path: PathBuf, alias: String) -> Self {
        Self::clause(path, Vec::new(), Some(alias), None)
    }

    pub(super) fn namespace(path: PathBuf, alias: String) -> Self {
        Self::clause(path, Vec::new(), None, Some(alias))
    }

    pub(super) fn side_effect(path: PathBuf) -> Self {
        Self::clause(path, Vec::new(), None, None)
    }

    pub(super) fn types(path: PathBuf) -> Self {
        WorkItem {
            side_effect_only: false,
            types_only: true,
            ..Self::side_effect(path)
        }
    }
}
