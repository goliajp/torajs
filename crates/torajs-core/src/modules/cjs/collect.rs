//! Loading every CommonJS module a program's `require` calls reach.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::dynamic::{self, Arm};
use super::{Call, Sites, Target, Unit, load};
use crate::ast::Ast;

/// A batch of literal requires still to load: the directory they
/// resolve against, the module that holds them, the calls.
type Todo = (PathBuf, usize, Vec<(usize, String)>);

/// The modules, each module's file, every `require` call met on the
/// way, and, for `require(<expr>)`, the requests the program can load.
#[derive(Default)]
pub(super) struct Graph {
    pub(super) units: Vec<Unit>,
    pub(super) paths: Vec<PathBuf>,
    pub(super) calls: Vec<Call>,
    /// each request key ([`dynamic::request_key`]) and what a
    /// `require(<expr>)` that names it answers
    pub(super) table: Vec<(String, Arm)>,
    /// the directory each module's requests are keyed against: 0 the
    /// entry's, `k + 1` module `k`'s
    pub(super) dirs: Vec<PathBuf>,
    /// the entry file's absolute path, none for standard input
    entry: Option<PathBuf>,
    by_path: HashMap<PathBuf, usize>,
    keys: HashSet<String>,
    /// the literal requires still to load: the directory they resolve
    /// against, the module that holds them, the calls
    todo: Vec<Todo>,
    /// code with `require(<expr>)` calls whose string literals are
    /// still to try as requests: the directory they resolve against,
    /// the module that holds them, the literals
    pending: Vec<(PathBuf, usize, Vec<String>)>,
}

/// Where a load can be undone to: a literal that only might be a
/// request must not turn a program that builds into one that does not.
struct Mark {
    ast: Ast,
    units: usize,
    calls: usize,
    table: usize,
    pending: usize,
    files: usize,
}

/// Load every module the entry's `sites` reach, transitively, then
/// every module a `require(<expr>)` may name ([`dynamic`]). `entry` is
/// the entry file's absolute path, none for standard input.
pub(super) fn collect(
    ast: &mut Ast,
    sites: Sites,
    base_dir: &Path,
    entry: Option<&Path>,
    conditions: &[&str],
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<Graph, String> {
    let mut g = Graph {
        entry: entry.map(Path::to_path_buf),
        ..Graph::default()
    };
    let key_dir = match entry.and_then(Path::parent) {
        Some(d) => d.to_path_buf(),
        None => (base_dir.canonicalize())
            .map_err(|e| format!("canonicalize {}: {e}", base_dir.display()))?,
    };
    g.dirs.push(key_dir);
    g.add(base_dir, 0, sites);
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
    /// Queue the `sites` of the code module `from` holds (0 the entry,
    /// `k + 1` module `k`), whose requests resolve against `dir`.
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
                let k = self.module(ast, path, files)?;
                self.calls.push((at, from, Target::Module(k)));
                if let Some(key) = dynamic::request_key(&self.dirs[from], from, &spec) {
                    self.enter(key, Arm::Module(k));
                }
            }
        }
        Ok(())
    }

    /// The module whose file is `path`, loaded and its requires queued
    /// if it is new.
    fn module(
        &mut self,
        ast: &mut Ast,
        path: PathBuf,
        files: &mut Vec<(PathBuf, Vec<u8>)>,
    ) -> Result<usize, String> {
        if let Some(&k) = self.by_path.get(&path) {
            return Ok(k);
        }
        let k = self.units.len();
        let (unit, own) = load::unit(ast, &path, k, files)?;
        let dir = path.parent().unwrap_or(&path).to_path_buf();
        self.units.push(unit);
        self.by_path.insert(path.clone(), k);
        self.paths.push(path);
        self.dirs.push(dir.clone());
        self.add(&dir, k + 1, own);
        Ok(k)
    }

    fn enter(&mut self, key: String, arm: Arm) {
        if self.keys.insert(key.clone()) {
            self.table.push((key, arm));
        }
    }

    /// Try the string literal `spec` of the code module `from` holds as
    /// a request a `require(<expr>)` there may name. A literal that
    /// names no file is no entry (the require throws `MODULE_NOT_FOUND`
    /// as for any other); one whose file does not load (an ES module, a
    /// parse error, a built-in module required inside it) leaves the
    /// program as it was, and the require throws why when it names it.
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
        let loaded = (self.module(ast, path, files))
            .and_then(|k| self.drain(ast, conditions, files).map(|()| k));
        match loaded {
            Ok(k) => self.enter(key, Arm::Module(k)),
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
            calls: self.calls.len(),
            table: self.table.len(),
            pending: self.pending.len(),
            files: files.len(),
        }
    }

    fn undo(&mut self, m: Mark, ast: &mut Ast, files: &mut Vec<(PathBuf, Vec<u8>)>) {
        *ast = m.ast;
        self.units.truncate(m.units);
        self.paths.truncate(m.units);
        self.dirs.truncate(m.units + 1);
        self.by_path.retain(|_, k| *k < m.units);
        self.calls.truncate(m.calls);
        for (key, _) in self.table.drain(m.table..) {
            self.keys.remove(&key);
        }
        self.pending.truncate(m.pending);
        self.todo.clear();
        files.truncate(m.files);
    }
}
