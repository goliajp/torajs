//! Where a load of a module that only might be required can be undone
//! to (`Graph::candidate`).

use std::path::PathBuf;

use super::Graph;
use crate::ast::Ast;

/// Where a load can be undone to: a literal that only might be a
/// request must not turn a program that builds into one that does not.
pub(super) struct Mark {
    ast: Ast,
    units: usize,
    holders: usize,
    calls: usize,
    esm_calls: usize,
    table: usize,
    pending: usize,
    files: usize,
}

impl Graph {
    pub(super) fn mark(&self, ast: &Ast, files: &[(PathBuf, Vec<u8>)]) -> Mark {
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

    pub(super) fn undo(&mut self, m: Mark, ast: &mut Ast, files: &mut Vec<(PathBuf, Vec<u8>)>) {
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
