//! What the ES module walk does for CommonJS.
//!
//! - an import of a CommonJS file walks a section that stands for the
//!   file ([`super::esm_import`]): its requires evaluate the module
//!   where the module graph puts the file, as Node evaluates a CommonJS
//!   module an ES module imports;
//! - an ES module's own free `require` calls are kept for
//!   [`super::link`], with the module's directory, as the entry's are;
//! - an ES module a literal require reaches joins the walk as a
//!   deferred namespace ([`super::require_esm`]), so it evaluates when
//!   the require runs.
//!
//! None of it runs for a program that names no CommonJS file and calls
//! no `require`.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use super::require_esm::Discovery;
use super::{Sites, esm_import, require_call, sites_in};
use crate::ast::{Ast, Stmt};
use crate::modules::deconflict::LibTableDelta;
use crate::modules::defer_phase::DeferState;
use crate::modules::resolve_state::ResolveState;
use crate::modules::work_item::WorkItem;

/// One walk's CommonJS state.
#[derive(Default)]
pub(in crate::modules) struct Walk {
    /// each CommonJS file an import names (the `j` of its section's
    /// `__cjsio<j>`) and the names imported from it so far
    imported: Vec<(PathBuf, Vec<String>)>,
    /// each loaded ES module that calls `require`: its file, its calls
    libs: Vec<(PathBuf, Sites)>,
    found: Discovery,
}

/// What a walk hands [`super::link`].
#[derive(Default)]
pub(in crate::modules) struct Walked {
    pub(super) libs: Vec<(PathBuf, Sites)>,
    /// each ES module a literal require names and the binding of its
    /// status record
    pub(super) esm: Vec<(PathBuf, String)>,
    /// the CommonJS files a literal require names that do not load
    pub(super) failed: std::collections::HashMap<PathBuf, super::load::Failure>,
    /// whether an import names a CommonJS file
    pub(super) imports: bool,
}

/// What a value walk loads: the section, the arena index its
/// expressions start at, its directory, its class-table delta.
type Loaded = (Vec<Stmt>, usize, PathBuf, LibTableDelta);

impl Walk {
    pub(in crate::modules) fn is_empty(&self) -> bool {
        self.imported.is_empty() && self.libs.is_empty()
    }

    /// At a walk's start: the ES modules the entry's literal requires
    /// (`sites`, resolved against `base_dir`) reach join `work`.
    pub(in crate::modules) fn begin(
        &mut self,
        ast: &Ast,
        sites: &Sites,
        base_dir: &Path,
        (entry, conditions): (Option<&Path>, &[&str]),
        work: &mut VecDeque<WorkItem>,
    ) {
        if sites.literal.is_empty() {
            return;
        }
        let todo = (sites.literal.iter())
            .map(|(_, spec)| (base_dir.to_path_buf(), spec.clone()))
            .collect();
        let found = self.found.follow(ast, todo, entry, conditions);
        work.extend(found);
    }

    /// A popped request: one of a CommonJS file asks for the names its
    /// section declares ([`esm_import::request`]).
    pub(in crate::modules) fn request(&mut self, mut w: WorkItem) -> Result<WorkItem, String> {
        if esm_import::is_commonjs(&w.path) && !w.types_only && !w.deferred {
            let j = self.import_index(&w.path);
            esm_import::request(&mut w, j, &mut self.imported[j].1)?;
        }
        Ok(w)
    }

    fn import_index(&mut self, path: &Path) -> usize {
        if let Some(j) = self.imported.iter().position(|(p, _)| p == path) {
            return j;
        }
        self.imported.push((path.to_path_buf(), Vec::new()));
        self.imported.len() - 1
    }

    /// The calls of a loaded section that holds `require` calls, kept
    /// for the link; the ES modules its literal requires reach join
    /// `work`. `path` is the section's file, `at` where its expressions
    /// start.
    fn note_lib(
        &mut self,
        ast: &Ast,
        (path, at, section): (&Path, usize, &[Stmt]),
        (entry, conditions): (Option<&Path>, &[&str]),
        work: &mut VecDeque<WorkItem>,
    ) {
        let sites = sites_in(ast, at..ast.exprs.len(), section);
        if sites.is_empty() {
            return;
        }
        let dir = path.parent().unwrap_or(path).to_path_buf();
        let todo = (sites.literal.iter())
            .map(|(_, spec)| (dir.clone(), spec.clone()))
            .collect();
        work.extend(self.found.follow(ast, todo, entry, conditions));
        self.libs.push((path.to_path_buf(), sites));
    }

    /// The walk is over: the calls it kept that still are `require`
    /// calls (the dead-copy sweep tombstones a section a repeat request
    /// parsed only to drop), and the deferred namespace of each ES
    /// module a require names.
    pub(in crate::modules) fn finish(self, ast: &Ast, defer: &DeferState) -> Walked {
        let live = |at: &usize| require_call(ast, &ast.exprs[*at]).is_some();
        let mut libs = self.libs;
        for (_, s) in &mut libs {
            s.literal.retain(|(at, _)| live(at));
            s.dynamic.retain(live);
        }
        libs.retain(|(_, s)| !s.is_empty());
        let esm = (self.found.esm.into_iter().enumerate())
            .filter(|(_, p)| defer.src_of(p).is_some())
            .map(|(e, p)| (p, super::require_esm::alias(e)))
            .collect();
        Walked {
            libs,
            esm,
            failed: self.found.failed,
            imports: !self.imported.is_empty(),
        }
    }
}

/// The section a value walk loads for the module `path`: a CommonJS
/// file's stands for it ([`esm_import::section`]); an ES module's is
/// read from its file, and its `require` calls kept.
pub(in crate::modules) fn load(
    st: &mut ResolveState,
    ast: &mut Ast,
    path: &Path,
    (base_dir, entry, conditions): (&Path, Option<&Path>, &[&str]),
) -> Result<Loaded, String> {
    let loaded = if esm_import::is_commonjs(path) {
        let j = st.cjs.import_index(path);
        let at = ast.exprs.len();
        let section = esm_import::section(ast, path, j, &st.cjs.imported[j].1)?;
        let dir = path.parent().unwrap_or(path).to_path_buf();
        (st.ns.exports).note(path, &section, &dir, conditions);
        (section, at, dir, LibTableDelta::default())
    } else {
        st.load_walked(ast, path, base_dir, conditions)?
    };
    if !crate::modules::load_builtin::is_builtin(path) {
        let (section, at) = (&loaded.0, loaded.1);
        (st.cjs).note_lib(ast, (path, at, section), (entry, conditions), &mut st.work);
    }
    Ok(loaded)
}
