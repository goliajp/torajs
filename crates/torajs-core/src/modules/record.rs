//! The module records of a program (ECMA-262 §16.2.1.7.1 ParseModule):
//! per module, the modules it requests and its import and export
//! entries, read from its own statements while they still have the
//! shape the source gave them.
//!
//! The table is built only when [`Ast::modules`] is `Some` on entry to
//! [`super::resolve_imports`]; every hook below returns at once
//! otherwise, so a build that does not ask for it reads nothing more.
//! The program the walk assembles does not read the table.

use std::path::{Path, PathBuf};

use crate::ast::{Ast, Stmt};

mod parse;

/// Every module of one program, in the order they loaded: the entry
/// first, then each module as the walk first loaded it, then the
/// CommonJS modules the link loaded.
#[derive(Debug, Clone, Default)]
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

#[derive(Debug, Clone, Default)]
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

#[cfg(test)]
mod tests;
