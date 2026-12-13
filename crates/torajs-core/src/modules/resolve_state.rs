//! Everything [`super::resolve_imports`] carries across worklist
//! iterations. The parent drives the BFS; this file answers what the
//! drive remembers between one request and the next, and why each
//! piece is kept the way it is.

use crate::ast::{Ast, Stmt};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use super::graph::ModuleGraph;
use super::{WorkItem, declaration, deconflict, ns_tables, static_resolution};

pub(super) struct ResolveState {
    pub(super) closure_files: Vec<(PathBuf, Vec<u8>)>,
    /// The arena range each load of a built-in module parsed into.
    pub(super) builtin_exprs: Vec<std::ops::Range<usize>>,
    /// Per-path "already injected" tracking. The set holds importer-
    /// visible names (= alias if Some, else orig) plus the sentinels
    /// `__default` / `__namespace` / `__se` for the non-named import
    /// forms. A path may be re-visited via a different request shape
    /// (e.g., a transitive re-export's nested load asking for a name
    /// not in the first visit's named list); the per-name filter
    /// de-duplicates injections without forcing first-encounter wins.
    pub(super) injected_names: HashMap<PathBuf, HashSet<String>>,
    pub(super) closure_paths: HashSet<PathBuf>,
    pub(super) work: VecDeque<WorkItem>,
    /// §16.2.1.5 — a module body runs AFTER every module it requests.
    /// The worklist is breadth-first, so pop order is the opposite;
    /// the graph is recorded here instead and the injected statements
    /// are spliced back in dependency post-order once the queue
    /// drains. An edge is whatever a walk pushed onto the worklist, so
    /// it needs no threading: [`ModuleGraph::edges_since`] reads the
    /// tail.
    pub(super) graph: ModuleGraph,
    /// 423-01 deconflict state — the committed-name set (entry decls +
    /// entry import bindings, see `deconflict::seed_seen_names`) plus
    /// each path's mangle memory (the same file re-parses per request,
    /// and the same decl must keep the same mangle).
    pub(super) seen_names: deconflict::SeedNames,
    pub(super) mangled_by_path: HashMap<PathBuf, HashMap<String, String>>,
    /// Knife C hidden-dep mangles keep their own per-path memory —
    /// NOT `mangled_by_path`: a later plain named request for a
    /// hidden-mangled export must re-inject bare, not trip the
    /// requested-collision reject (see `deconflict_lib_section`).
    pub(super) hidden_by_path: HashMap<PathBuf, HashMap<String, String>>,
    /// Per path, the lib's own import bindings the census of names
    /// moved (see `deconflict::mangle_colliding_import_bindings`).
    pub(super) import_mangles_by_path: HashMap<PathBuf, HashMap<String, String>>,
    pub(super) mangle_seq: usize,
    /// Per path, each declaration's own name → the spelling it first
    /// landed under (see `repeat_request::bind_repeat_decls`).
    pub(super) landed_by_path: HashMap<PathBuf, HashMap<String, String>>,
    /// Every `(later, first)` spelling pair a repeat landing bound
    /// (see `repeat_request::follow_aliases`).
    pub(super) repeat_aliases: Vec<(String, String)>,
    /// Import spellings bound to the entry's own bindings without a
    /// walk (`entry_namespace::bind_entry_self_imports`) — resolved
    /// requests with no injected declaration behind them.
    pub(super) entry_self_bindings: HashSet<String>,
    /// Statements injected on behalf of one module, keyed by its path
    /// so the dependency-order splice can reassemble them. A path may
    /// be walked more than once (a later request asking for a name the
    /// first visit did not want); the later visit appends.
    pub(super) injections_by_path: HashMap<PathBuf, Vec<Stmt>>,
    pub(super) optional_types: Option<Box<super::types_lane::optional::PendingPaths>>,
    /// The namespace tables — see `ns_tables::NsTables`.
    pub(super) ns: ns_tables::NsTables,
    /// §16.2.1.6.3 ambiguity ledger — see `inject_export::Landings`.
    pub(super) landing_first: HashMap<String, PathBuf>,
    pub(super) ambiguous_locals: HashSet<String>,
    /// The alias a path's default export materialized under. A
    /// module's default is ONE export but nothing stops several
    /// requests wanting it under different names (`export { default
    /// as X } from "m"` beside `export { default } from "m"`); the
    /// first request wins the `let <alias> = <expr>` and every later
    /// alias binds to the first — re-walking would re-lower the same
    /// ExprId.
    pub(super) default_bound_as: HashMap<PathBuf, String>,
    pub(super) ledger: static_resolution::LedgerState,
    /// Whether the entry's static closure is still being walked —
    /// [`super::load_lib::pop_phased`] clears it once that drains.
    pub(super) static_phase: bool,
    /// The module bodies an `import()` runs — see `dyn_body`.
    pub(super) dyn_bodies: super::dyn_body::DynBodies,
    /// Every module a walk reached before the static closure drained:
    /// its body runs at program start, never at an `import()`
    /// (`dyn_body::evaluation_role`).
    pub(super) runs_at_startup: HashSet<PathBuf>,
    /// The `import defer` groups — see `defer_phase`.
    pub(super) defer: super::defer_phase::DeferState,
    /// What the walk keeps and adds for CommonJS — see `cjs::walk`.
    pub(super) cjs: super::cjs::walk::Walk,
    /// Type imports seen in any walked module, as (source path,
    /// exported name, local spelling) — see
    /// `types_lane::note_type_aliases`.
    pub(super) type_aliases: Vec<(PathBuf, String, String)>,
    /// Every class declaration a types-only walk read, with its module
    /// and the export spelling it answers to (`types_lane::walk_types`);
    /// the ones a type-only import names and no value walk landed are
    /// injected for their shape (`types_lane::inject_ambient_classes`).
    pub(super) ambient_classes: Vec<(PathBuf, String, Stmt)>,
    /// Per JavaScript module, the type its declaration file gives each
    /// of its declarations, by the declaration's own name
    /// (`declaration::faces_for`).
    pub(super) declared_faces: HashMap<PathBuf, declaration::Faces>,
    /// The declaration file each JavaScript module is read with.
    pub(super) declarations: declaration::Chosen,
    /// The JavaScript modules last loaded while no declaration file was
    /// known for them (`assemble::declare_late`).
    pub(super) undeclared: HashSet<PathBuf>,
    /// The module last walked, the entry at first.
    pub(super) walked: super::work_item::Requester,
    /// The `import.meta` accessor keys this walk handed out, the
    /// entry's first (`import_meta::entry_keys`).
    pub(super) meta_keys: super::symbol::Keys,
}

impl ResolveState {
    /// Read the declaration file of the module `path` for the imports of
    /// the module `by`; a module importers read apart loses the faces an
    /// earlier one gave it. A JavaScript importer reads none.
    pub(super) fn note_declaration(&mut self, path: &Path, by: &super::work_item::Requester) {
        if !by.javascript && self.declarations.note(path, &by.dir, by.real) {
            self.declared_faces.remove(path);
        }
    }

    pub(super) fn new(
        ast: &Ast,
        base_dir: &Path,
        entry: Option<&Path>,
        conditions: &[&str],
        dyn_off: bool,
    ) -> Self {
        // the entry's imports resolve first, as `seed_requests` queues them
        let javascript = entry.is_some_and(declaration::is_javascript);
        declaration::asked::forget();
        declaration::asked::walking(javascript);
        ResolveState {
            closure_files: Vec::new(),
            builtin_exprs: Vec::new(),
            injected_names: HashMap::new(),
            closure_paths: HashSet::new(),
            work: VecDeque::new(),
            graph: ModuleGraph::default(),
            seen_names: deconflict::seed_seen_names(ast, base_dir, conditions),
            mangled_by_path: HashMap::new(),
            hidden_by_path: HashMap::new(),
            import_mangles_by_path: HashMap::new(),
            mangle_seq: 0,
            landed_by_path: HashMap::new(),
            ambient_classes: Vec::new(),
            declared_faces: HashMap::new(),
            declarations: declaration::Chosen::default(),
            undeclared: HashSet::new(),
            walked: super::work_item::Requester {
                dir: base_dir.to_path_buf(),
                javascript,
                real: false,
            },
            repeat_aliases: Vec::new(),
            entry_self_bindings: HashSet::new(),
            injections_by_path: HashMap::new(),
            optional_types: None,
            ns: ns_tables::NsTables::default(),
            landing_first: HashMap::new(),
            ambiguous_locals: HashSet::new(),
            default_bound_as: HashMap::new(),
            ledger: static_resolution::LedgerState::default(),
            static_phase: true,
            dyn_bodies: super::dyn_body::DynBodies::new(dyn_off),
            runs_at_startup: HashSet::new(),
            defer: Default::default(),
            cjs: Default::default(),
            type_aliases: entry_type_aliases(ast, base_dir, conditions),
            meta_keys: Default::default(),
        }
    }
}

fn entry_type_aliases(
    ast: &Ast,
    base_dir: &Path,
    conditions: &[&str],
) -> Vec<(PathBuf, String, String)> {
    let mut out = Vec::new();
    for s in &ast.stmts {
        super::types_lane::note_type_aliases(&mut out, base_dir, s, conditions);
    }
    out
}
