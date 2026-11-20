//! The module records of a program (ECMA-262 §16.2.1.7.1 ParseModule):
//! per module, the modules it requests and its import and export
//! entries, read from its own statements while they still have the
//! shape the source gave them.
//!
//! The table is built only when [`Ast::modules`] is `Some` on entry to
//! [`super::resolve_imports`]; every hook below returns at once
//! otherwise, so a build that does not ask for it reads nothing more.
//! The program the walk assembles does not read the table.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::graph::ModuleGraph;
use crate::ast::{Ast, Stmt};

mod parse;

/// Every module of one program, in the order they loaded: the entry
/// first, then each module as the walk first loaded it, then the
/// CommonJS modules the link loaded.
#[derive(PartialEq, Debug, Clone, Default)]
pub struct ModuleTable {
    pub records: Vec<ModuleRecord>,
    /// The order the walk splices module bodies in
    /// (`ModuleGraph::evaluation_order`), the entry left out.
    pub walk_order: Vec<PathBuf>,
    /// Per module of the walk, the strongly connected component it is
    /// evaluated with, as the position the component's evaluation ends
    /// at; `None` when the graph holds an `import defer` request, whose
    /// components the walk works out only with the deferred modules'
    /// asynchronous dependencies at hand.
    pub walk_scc: Option<Vec<(PathBuf, u32)>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModuleForm {
    #[default]
    Esm,
    Cjs,
    Json,
    Text,
    Bytes,
    Builtin,
}

#[derive(PartialEq, Debug, Clone, Default)]
pub struct ModuleRecord {
    /// The path the resolver names the module by; a built-in module's
    /// is `node:<name>`.
    pub path: PathBuf,
    pub form: ModuleForm,
    /// In source order, each request once: static requests, then
    /// `import()` calls, then `require` calls.
    pub requested: Vec<Request>,
    pub imports: Vec<ImportEntry>,
    pub local_exports: Vec<LocalExport>,
    pub indirect_exports: Vec<IndirectExport>,
    /// `export * from` requests, as indices into `requested`.
    pub star_exports: Vec<u32>,
    pub has_tla: bool,
    /// The index of the record its strongly connected component was
    /// entered through.
    pub scc: u32,
    /// Its position in the depth-first post-order over evaluation-phase
    /// import edges.
    pub post_order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestKind {
    Import,
    DynamicImport,
    Require,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Evaluation,
    Defer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// `None` for a specifier computed when the code runs.
    pub specifier: Option<String>,
    pub kind: RequestKind,
    pub phase: Phase,
    pub attributes: Vec<(String, String)>,
    /// The module the specifier resolves to.
    pub resolved: Option<PathBuf>,
    /// Its index in the table; `None` when no record holds it.
    pub target: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportEntry {
    pub request: u32,
    /// `None` imports the namespace object.
    pub import_name: Option<String>,
    pub local: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalExport {
    pub export_name: String,
    pub local: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndirectExport {
    pub export_name: String,
    pub request: u32,
    /// `None` exports the requested module's namespace object
    /// (`export * as ns from`).
    pub import_name: Option<String>,
}

/// How a module is named where the table is shown: its identity as
/// the shared module symbols spell it (`super::symbol`), relative to
/// `base_dir`, the identity the `import.meta` accessors are keyed on.
/// The entry read from stdin is recorded at `super::symbol::STDIN`,
/// which is its identity already.
pub fn identity(path: &Path, base_dir: &Path) -> Result<String, String> {
    if path == Path::new(super::symbol::STDIN) {
        return Ok(super::symbol::STDIN.to_string());
    }
    super::import_meta::identity(path, base_dir)
}

/// The entry's record, read before any walk rewrites its statements.
pub(super) fn note_entry(ast: &mut Ast, base_dir: &Path, entry: Option<&Path>, conds: &[&str]) {
    if ast.modules.is_none() {
        return;
    }
    let path = match entry {
        Some(p) => p.canonicalize().unwrap_or_else(|_| p.to_path_buf()),
        None => PathBuf::from(super::symbol::STDIN),
    };
    let record = parse::read(ast, &ast.stmts, 0..ast.exprs.len(), base_dir, conds);
    if let Some(t) = ast.modules.as_mut() {
        t.records = vec![ModuleRecord { path, ..record }];
    }
}

/// The record of the module `path` a walk just loaded: `section` its
/// statements, `exprs` its arena range, `dir` the directory its
/// requests resolve against. A module loaded again keeps its first
/// record.
pub(super) fn note(
    ast: &mut Ast,
    path: &Path,
    (section, exprs): (&[Stmt], std::ops::Range<usize>),
    dir: &Path,
    conds: &[&str],
) {
    let Some(t) = ast.modules.as_ref() else {
        return;
    };
    if t.records.iter().any(|r| r.path == path) {
        return;
    }
    let mut record = parse::read(ast, section, exprs, dir, conds);
    record.path = path.to_path_buf();
    record.form = if super::load_builtin::is_builtin(path) {
        ModuleForm::Builtin
    } else if path.extension().is_some_and(|e| e == "json") {
        ModuleForm::Json
    } else {
        ModuleForm::Esm
    };
    if let Some(t) = ast.modules.as_mut() {
        t.records.push(record);
    }
}

/// What the link loaded for CommonJS: each module's file, and each
/// `require` call as its arena index, the file of the code holding it
/// (`None` for the entry) and the file it loads.
pub(super) type Required = (Vec<PathBuf>, Vec<(usize, Option<PathBuf>, Option<PathBuf>)>);

/// The records of the CommonJS modules the link loaded, and the
/// `require` calls as requests of the module holding them; `required`
/// is read only when the table is built.
pub(super) fn note_cjs(ast: &mut Ast, required: impl FnOnce() -> Required) {
    let Some(t) = ast.modules.as_mut() else {
        return;
    };
    let (modules, calls) = required();
    for path in modules {
        if !t.records.iter().any(|r| r.path == path) {
            let form = ModuleForm::Cjs;
            t.records.push(ModuleRecord {
                path,
                form,
                ..ModuleRecord::default()
            });
        }
    }
    for (at, holder, to) in calls {
        // the section standing for a CommonJS file an ES module imports
        // requires the file itself: the import is the request
        if holder.is_some() && holder == to {
            continue;
        }
        let k = match holder {
            None => Some(0),
            Some(h) => t.records.iter().position(|r| r.path == h),
        };
        let Some(r) = k.map(|k| &mut t.records[k]) else {
            continue;
        };
        let specifier = match &ast.exprs[at] {
            crate::ast::Expr::Call { args, .. } => {
                match args.first().map(|a| &ast.exprs[a.0 as usize]) {
                    Some(crate::ast::Expr::String(s)) => s.as_str().map(str::to_string),
                    _ => None,
                }
            }
            _ => None,
        };
        let q = Request {
            specifier,
            kind: RequestKind::Require,
            phase: Phase::Evaluation,
            attributes: Vec::new(),
            resolved: to,
            target: None,
        };
        if !r.requested.contains(&q) {
            r.requested.push(q);
        }
    }
    order(t);
}

/// Once a walk is over: the walk's evaluation order and components
/// kept for [`ModuleTable::reconcile`], and the table ordered.
pub(super) fn settle(ast: &mut Ast, graph: &ModuleGraph) {
    let Some(t) = ast.modules.as_mut() else {
        return;
    };
    let entry = t.records.first().map(|r| r.path.clone());
    let not_entry = |p: &PathBuf| Some(p) != entry.as_ref();
    t.walk_order = (graph.evaluation_order().into_iter())
        .filter(not_entry)
        .collect();
    t.walk_scc = (!graph.defers()).then(|| {
        let super::graph::EvalOrder { order, span } = graph.order_with(&HashMap::new());
        (order.into_iter().filter(not_entry))
            .map(|p| {
                let end = span[&p].1 as u32;
                (p, end)
            })
            .collect()
    });
    order(t);
}

/// Each request's target, the form of the text and bytes modules, and
/// the post-order and components over evaluation-phase imports: depth
/// first from the entry, then from each module not reached yet, in
/// table order (Tarjan's walk).
fn order(t: &mut ModuleTable) {
    let at: HashMap<PathBuf, u32> = (t.records.iter().enumerate())
        .map(|(k, r)| (r.path.clone(), k as u32))
        .collect();
    let mut synthetic: Vec<(u32, ModuleForm)> = Vec::new();
    for q in t.records.iter_mut().flat_map(|r| r.requested.iter_mut()) {
        q.target = q.resolved.as_ref().and_then(|p| at.get(p).copied());
        let form = match q.attributes.iter().find(|(k, _)| k == "type") {
            Some((_, v)) if v == "text" => ModuleForm::Text,
            Some((_, v)) if v == "bytes" => ModuleForm::Bytes,
            _ => continue,
        };
        synthetic.extend(q.target.map(|k| (k, form)));
    }
    for (k, form) in synthetic {
        t.records[k as usize].form = form;
    }
    let edges: Vec<Vec<usize>> = (t.records.iter())
        .map(|r| {
            (r.requested.iter())
                .filter(|q| q.kind == RequestKind::Import && q.phase == Phase::Evaluation)
                .filter_map(|q| q.target.map(|k| k as usize))
                .collect()
        })
        .collect();
    let n = edges.len();
    let mut w = Tarjan {
        edges: &edges,
        index: vec![None; n],
        low: vec![0; n],
        stack: Vec::new(),
        seen: 0,
        post: vec![0; n],
        scc: vec![0; n],
        done: 0,
    };
    for k in 0..n {
        w.visit(k);
    }
    for (k, r) in t.records.iter_mut().enumerate() {
        r.post_order = w.post[k];
        r.scc = w.scc[k];
    }
}

struct Tarjan<'a> {
    edges: &'a [Vec<usize>],
    index: Vec<Option<usize>>,
    low: Vec<usize>,
    stack: Vec<usize>,
    seen: usize,
    post: Vec<u32>,
    scc: Vec<u32>,
    done: u32,
}

impl Tarjan<'_> {
    fn visit(&mut self, v: usize) {
        if self.index[v].is_some() {
            return;
        }
        let i = self.seen;
        self.seen += 1;
        self.index[v] = Some(i);
        self.low[v] = i;
        self.stack.push(v);
        for &d in &self.edges[v] {
            match self.index[d] {
                None => {
                    self.visit(d);
                    self.low[v] = self.low[v].min(self.low[d]);
                }
                Some(di) if self.stack.contains(&d) => self.low[v] = self.low[v].min(di),
                Some(_) => {}
            }
        }
        self.post[v] = self.done;
        self.done += 1;
        if self.low[v] == i {
            while let Some(m) = self.stack.pop() {
                self.scc[m] = v as u32;
                if m == v {
                    break;
                }
            }
        }
    }
}

/// The table's order and components beside the walk's, on the modules
/// both hold, the entry left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciled {
    pub order_agrees: bool,
    /// `None` when the walk's components are not known (`walk_scc`).
    pub scc_agrees: Option<bool>,
    pub only_table: Vec<PathBuf>,
    pub only_walk: Vec<PathBuf>,
}

impl ModuleTable {
    pub fn reconcile(&self) -> Reconciled {
        let mut table: Vec<&ModuleRecord> = self.records.iter().skip(1).collect();
        table.sort_by_key(|r| r.post_order);
        let walked: HashSet<&PathBuf> = self.walk_order.iter().collect();
        let held: HashSet<&PathBuf> = table.iter().map(|r| &r.path).collect();
        let ours: Vec<&PathBuf> = (table.iter().map(|r| &r.path))
            .filter(|p| walked.contains(p))
            .collect();
        let theirs: Vec<&PathBuf> = (self.walk_order.iter())
            .filter(|p| held.contains(p))
            .collect();
        let scc: HashMap<&PathBuf, u32> = table.iter().map(|r| (&r.path, r.scc)).collect();
        let scc_agrees = self.walk_scc.as_ref().map(|walk| {
            let (mut there, mut back) = (HashMap::new(), HashMap::new());
            (walk.iter())
                .filter_map(|(p, c)| scc.get(p).map(|o| (*o, *c)))
                .all(|(o, c)| *there.entry(o).or_insert(c) == c && *back.entry(c).or_insert(o) == o)
        });
        Reconciled {
            order_agrees: ours == theirs,
            scc_agrees,
            only_table: (table.iter())
                .filter(|r| !walked.contains(&r.path))
                .map(|r| r.path.clone())
                .collect(),
            only_walk: (self.walk_order.iter())
                .filter(|p| !held.contains(p))
                .cloned()
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests;
