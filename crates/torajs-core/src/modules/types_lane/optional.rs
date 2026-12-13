//! Optional member origins belong to declarations, while the checker's
//! tables use their final spellings. Keep them with the injected declarations
//! until the walk knows which declarations it can publish.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::ast::Stmt;
use crate::ast::optional_members::{OptionalMembers, TypeOptionalMembers};

#[derive(Default)]
pub(in crate::modules) struct Origins(HashMap<usize, TypeOptionalMembers>);

#[derive(Default)]
struct InterfaceGroup {
    positions: Vec<usize>,
    origin: Option<TypeOptionalMembers>,
}

impl InterfaceGroup {
    fn add(&mut self, index: usize, incoming: Option<TypeOptionalMembers>) {
        self.positions.push(index);
        if let Some(incoming) = incoming {
            match self.origin.as_mut() {
                Some(origin) => Arc::make_mut(origin).extend(incoming.iter().cloned()),
                None => self.origin = Some(incoming),
            }
        }
    }
}

impl Origins {
    /// Collect separately for each parse section, before its names are changed.
    pub(in crate::modules) fn collect(
        out: &mut Option<Box<Self>>,
        offset: usize,
        stmts: &mut [Stmt],
    ) {
        let mut interfaces = HashMap::<&str, InterfaceGroup>::new();
        count(Event::Scanned, stmts.len());
        for (index, stmt) in stmts.iter_mut().enumerate() {
            let decl = declaration(stmt);
            let Stmt::TypeDecl {
                name,
                interface,
                optional,
                ..
            } = decl
            else {
                continue;
            };
            let index = offset + index;
            let origin = optional.take();
            if let Some(origin) = &origin {
                count(Event::Collected, origin.len());
            }
            if *interface {
                interfaces.entry(name).or_default().add(index, origin);
            } else if let Some(origin) = origin {
                out.get_or_insert_with(Box::default).0.insert(index, origin);
            }
        }
        for group in interfaces.into_values() {
            if let Some(origin) = group.origin {
                let sources = &mut out.get_or_insert_with(Box::default).0;
                for index in group.positions {
                    sources.insert(index, Arc::clone(&origin));
                }
            }
        }
    }

    pub(in crate::modules) fn at(&self, index: usize) -> Option<&TypeOptionalMembers> {
        count(Event::Queried, 1);
        self.0.get(&index)
    }

    pub(in crate::modules) fn restore(&mut self, index: usize, stmt: &mut Stmt) -> bool {
        count(Event::Queried, 1);
        let Some(origin) = self.0.remove(&index) else {
            return false;
        };
        let Stmt::TypeDecl { optional, .. } = declaration(stmt) else {
            unreachable!("module preparation preserves declaration positions")
        };
        *optional = Some(origin);
        true
    }
}

fn declaration(stmt: &mut Stmt) -> &mut Stmt {
    match stmt {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => inner.as_mut(),
        stmt => stmt,
    }
}

pub(in crate::modules) fn carry(origin: Option<&TypeOptionalMembers>, decl: &mut Stmt) -> bool {
    let Some(origin) = origin else { return false };
    let Stmt::TypeDecl { optional, .. } = decl else {
        unreachable!("only a claimed type declaration receives an origin")
    };
    *optional = Some(Arc::clone(origin));
    true
}

pub(in crate::modules) fn has_origin(added: &[Stmt]) -> bool {
    added.iter().any(|stmt| {
        matches!(
            stmt,
            Stmt::TypeDecl {
                optional: Some(_),
                ..
            }
        )
    })
}

#[derive(Default)]
pub(in crate::modules) struct PendingPaths(HashSet<PathBuf>);

pub(in crate::modules) fn note_path(
    paths: &mut Option<Box<PendingPaths>>,
    path: impl AsRef<Path> + Into<PathBuf>,
) {
    let paths = &mut paths.get_or_insert_with(Box::default).0;
    if !paths.contains(path.as_ref()) {
        paths.insert(path.into());
    }
}

/// Read only the paths on which an optional declaration actually landed.
/// The declaration-file comparison has already discarded divergent ones.
pub(in crate::modules) fn retained(
    paths: Option<Box<PendingPaths>>,
    injections: &mut HashMap<PathBuf, Vec<Stmt>>,
) -> Vec<(String, TypeOptionalMembers)> {
    let mut retained = Vec::new();
    if let Some(paths) = paths {
        for path in paths.0 {
            for stmt in injections.get_mut(&path).into_iter().flatten() {
                if let Stmt::TypeDecl { name, optional, .. } = stmt {
                    count(Event::Retained, 1);
                    if let Some(origin) = optional.take() {
                        retained.push((name.clone(), origin));
                    }
                }
            }
        }
    }
    retained
}

pub(in crate::modules) fn publish(
    table: &mut OptionalMembers,
    retained: Vec<(String, TypeOptionalMembers)>,
) {
    for (name, origin) in retained {
        count(Event::Published, origin.len());
        table.publish_type(&name, &origin);
    }
}

#[derive(Clone, Copy)]
enum Event {
    Scanned,
    Collected,
    Queried,
    Retained,
    Published,
}

#[cfg(test)]
fn count(event: Event, amount: usize) {
    COUNTS.with(|counts| {
        if let Some(counts) = counts.borrow_mut().as_mut() {
            counts[event as usize] += amount;
        }
    });
}

#[cfg(not(test))]
fn count(_: Event, _: usize) {}

#[cfg(test)]
thread_local! {
    static COUNTS: std::cell::RefCell<Option<[usize; 5]>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
#[path = "optional_tests.rs"]
mod tests;
