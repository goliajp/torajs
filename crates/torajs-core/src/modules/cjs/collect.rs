//! Loading every CommonJS module a program's `require` calls reach.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::dynamic::{self, Arm};
use super::{Call, Sites, Target, Unit, load};
use crate::ast::Ast;

/// A batch of literal requires still to load: the directory they
/// resolve against, their holder, the calls.
type Todo = (PathBuf, usize, Vec<(usize, String)>);

/// The modules, each module's file, every `require` call met on the
/// way, and, for `require(<expr>)`, the requests the program can load.
///
/// Code that holds `require` calls is a holder: 0 the entry, then each
/// ES module with `require` calls of its own, then each module as it
/// loads. A call passes its holder's index as the code that holds it.
#[derive(Default)]
pub(super) struct Graph {
    pub(super) units: Vec<Unit>,
    pub(super) paths: Vec<PathBuf>,
    pub(super) calls: Vec<Call>,
    /// the holder of each module
    pub(super) holder: Vec<usize>,
    /// the file of each holder past the entry
    pub(super) holder_files: Vec<PathBuf>,
    /// each `require` that names an ES module: its arena index and the
    /// module's index in `esm`
    pub(super) esm_calls: Vec<(usize, usize)>,
    /// the ES modules a literal require names, as the walk found them
    /// ([`super::require_esm`])
    esm: Vec<PathBuf>,
    /// each request key ([`dynamic::request_key`]) and what a
    /// `require(<expr>)` that names it answers
    pub(super) table: Vec<(String, Arm)>,
    /// the directory each holder's requests are keyed against
    pub(super) dirs: Vec<PathBuf>,
    /// the entry file's absolute path, none for standard input
    entry: Option<PathBuf>,
    by_path: HashMap<PathBuf, usize>,
    keys: HashSet<String>,
    /// the literal requires still to load: the directory they resolve
    /// against, their holder, the calls
    todo: Vec<Todo>,
    /// code with `require(<expr>)` calls whose string literals are
    /// still to try as requests: the directory they resolve against,
    /// their holder, the literals
    pending: Vec<(PathBuf, usize, Vec<String>)>,
}

/// Where a load can be undone to: a literal that only might be a
/// request must not turn a program that builds into one that does not.
struct Mark {
    ast: Ast,
    units: usize,
    holders: usize,
    calls: usize,
    esm_calls: usize,
    table: usize,
    pending: usize,
    files: usize,
}

/// Load every module the entry's `sites` and the ES modules' `libs`
/// (each module's file and its sites) reach, transitively, then every
/// module a `require(<expr>)` may name ([`dynamic`]). `entry` is the
/// entry file's absolute path, none for standard input; `esm` the ES
/// modules the walk found a literal require names.
pub(super) fn collect(
    ast: &mut Ast,
    (sites, libs): (Sites, Vec<(PathBuf, Sites)>),
    esm: Vec<PathBuf>,
    (base_dir, entry): (&Path, Option<&Path>),
    conditions: &[&str],
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<Graph, String> {
    let mut g = Graph {
        entry: entry.map(Path::to_path_buf),
        esm,
        ..Graph::default()
    };
    let key_dir = match entry.and_then(Path::parent) {
        Some(d) => d.to_path_buf(),
        None => (base_dir.canonicalize())
            .map_err(|e| format!("canonicalize {}: {e}", base_dir.display()))?,
    };
    g.dirs.push(key_dir);
    g.add(base_dir, 0, sites);
    let mut by_lib: HashMap<PathBuf, usize> = HashMap::new();
    for (path, sites) in libs {
        let dir = path.parent().unwrap_or(&path).to_path_buf();
        let h = *(by_lib.entry(path.clone())).or_insert_with(|| g.holder_of(path, dir.clone()));
        g.add(&dir, h, sites);
    }
    g.drain(ast, conditions, files)?;
    while !g.pending.is_empty() {
        let (dir, from, strings) = g.pending.remove(0);
        for spec in strings {
            g.candidate(ast, &dir, from, &spec, conditions, files);
        }
    }
    Ok(g)
}

impl Graph {
    /// A new holder whose file is `path` and whose requests are keyed
    /// against `dir`.
    fn holder_of(&mut self, path: PathBuf, dir: PathBuf) -> usize {
        self.holder_files.push(path);
        self.dirs.push(dir);
        self.dirs.len() - 1
    }

    /// Queue the `sites` of the holder `from`, whose requests resolve
    /// against `dir`.
    fn add(&mut self, dir: &Path, from: usize, sites: Sites) {
        (self.calls).extend(sites.dynamic.iter().map(|&at| (at, from, Target::Dynamic)));
        if !sites.dynamic.is_empty() {
            (self.pending).push((dir.to_path_buf(), from, sites.strings));
        }
        self.todo.push((dir.to_path_buf(), from, sites.literal));
    }

    /// Load every module the queued literal requires reach.
    fn drain(
        &mut self,
        ast: &mut Ast,
        conditions: &[&str],
        files: &mut Vec<(PathBuf, Vec<u8>)>,
    ) -> Result<(), String> {
        while let Some((dir, from, sites)) = self.todo.pop() {
            for (at, spec) in sites {
                let Some(path) =
                    super::super::resolve_path::resolve_require(&dir, &spec, conditions)?
                else {
                    self.calls.push((at, from, Target::Missing(spec)));
                    continue;
                };
                let arm = match self.module(ast, path.clone(), files)? {
                    Some(k) => {
                        self.calls.push((at, from, Target::Module(k)));
                        Arm::Module(k)
                    }
                    None => {
                        let e = self.esm_index(&path)?;
                        self.esm_calls.push((at, e));
                        Arm::Esm(e)
                    }
                };
                if let Some(key) = dynamic::request_key(&self.dirs[from], from, &spec) {
                    self.enter(key, arm);
                }
            }
        }
        Ok(())
    }

    /// The module whose file is `path`, loaded and its requires queued
    /// if it is new; none when the file is an ES module.
    fn module(
        &mut self,
        ast: &mut Ast,
        path: PathBuf,
        files: &mut Vec<(PathBuf, Vec<u8>)>,
    ) -> Result<Option<usize>, String> {
        if let Some(&k) = self.by_path.get(&path) {
            return Ok(Some(k));
        }
        let k = self.units.len();
        let Some((unit, own)) = load::unit(ast, &path, k, files)? else {
            return Ok(None);
        };
        let dir = path.parent().unwrap_or(&path).to_path_buf();
        self.units.push(unit);
        self.by_path.insert(path.clone(), k);
        self.paths.push(path.clone());
        let h = self.holder_of(path, dir.clone());
        self.holder.push(h);
        self.add(&dir, h, own);
        Ok(Some(k))
    }

    /// The index of the ES module `path` among those the walk found a
    /// literal require names. One it did not find is required only from
    /// a module a `require(<expr>)` loads, whose code the walk never read.
    fn esm_index(&self, path: &Path) -> Result<usize, String> {
        (self.esm.iter().position(|p| p == path)).ok_or_else(|| {
            format!(
                "require {}: the file is an ES module, and tr requires one only from code \
                 the build reads without a require(<expr>) yet",
                path.display()
            )
        })
    }

    fn enter(&mut self, key: String, arm: Arm) {
        if self.keys.insert(key.clone()) {
            self.table.push((key, arm));
        }
    }

    /// Try the string literal `spec` of the code the holder `from` holds
    /// as a request a `require(<expr>)` there may name. A literal that
    /// names no file is no entry (the require throws `MODULE_NOT_FOUND`
    /// as for any other); one whose file does not load (a parse error, a
    /// built-in module required inside it) leaves the program as it was,
    /// and the require throws why when it names it.
    fn candidate(
        &mut self,
        ast: &mut Ast,
        dir: &Path,
        from: usize,
        spec: &str,
        conditions: &[&str],
        files: &mut Vec<(PathBuf, Vec<u8>)>,
    ) {
        let Some(key) = dynamic::request_key(&self.dirs[from], from, spec) else {
            return;
        };
        if self.keys.contains(&key) {
            return;
        }
        let path = match super::super::resolve_path::resolve_require(dir, spec, conditions) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(why) if dynamic::is_path(spec) => return self.enter(key, Arm::Fails(why)),
            Err(_) => return,
        };
        // the entry is no CommonJS module of the program
        if self.entry.as_deref() == Some(path.as_path()) {
            return;
        }
        // a loaded module needs no undo point: only a new one can fail
        if let Some(&k) = self.by_path.get(&path) {
            return self.enter(key, Arm::Module(k));
        }
        let mark = self.mark(ast, files);
        let loaded = match self.module(ast, path.clone(), files) {
            Ok(Some(k)) => self.drain(ast, conditions, files).map(|()| Arm::Module(k)),
            Ok(None) => self.esm_index(&path).map(Arm::Esm),
            Err(why) => Err(why),
        };
        match loaded {
            Ok(arm) => self.enter(key, arm),
            Err(why) => {
                self.undo(mark, ast, files);
                self.enter(key, Arm::Fails(why));
            }
        }
    }

    fn mark(&self, ast: &Ast, files: &[(PathBuf, Vec<u8>)]) -> Mark {
        Mark {
            ast: ast.clone(),
            units: self.units.len(),
            holders: self.dirs.len(),
            calls: self.calls.len(),
            esm_calls: self.esm_calls.len(),
            table: self.table.len(),
            pending: self.pending.len(),
            files: files.len(),
        }
    }

    fn undo(&mut self, m: Mark, ast: &mut Ast, files: &mut Vec<(PathBuf, Vec<u8>)>) {
        *ast = m.ast;
        self.units.truncate(m.units);
        self.paths.truncate(m.units);
        self.holder.truncate(m.units);
        self.dirs.truncate(m.holders);
        self.holder_files.truncate(m.holders - 1);
        self.by_path.retain(|_, k| *k < m.units);
        self.calls.truncate(m.calls);
        self.esm_calls.truncate(m.esm_calls);
        for (key, _) in self.table.drain(m.table..) {
            self.keys.remove(&key);
        }
        self.pending.truncate(m.pending);
        self.todo.clear();
        files.truncate(m.files);
    }
}
