//! Each declaration file a build reads, read and parsed once: the files
//! of a module read apart are compared every time an importer adds one,
//! and a package installed twice over often ships the same text twice.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::ast::{Ast, PropKey, Stmt};

use super::Declared;

/// A declaration file's type declarations by name: every declaration
/// of the name (merged interfaces) as compared, with what the parser
/// keeps of it apart from the fields (its optional members, its literal
/// types), and the annotations they hold.
pub(super) type Types = HashMap<String, (String, Vec<String>)>;

/// What a declaration file says.
pub(in crate::modules) struct Read {
    pub(in crate::modules) text: String,
    /// what it declares, `Err` when this reader does not understand it
    pub(in crate::modules) declared: Result<Declared, String>,
    /// its faces in order, as compared; `None` when it does not read
    pub(super) faces: Option<Vec<(String, String)>>,
    /// `None` when it does not parse
    pub(super) types: Option<Types>,
}

#[derive(Default)]
pub(super) struct Files {
    by_path: HashMap<PathBuf, Option<Rc<Read>>>,
    /// the files read, by the length of their text
    by_len: HashMap<usize, Vec<Rc<Read>>>,
}

impl Files {
    /// The file at `path`, read on first asking; `None` when it does
    /// not read.
    pub(super) fn get(&mut self, path: &Path) -> Option<Rc<Read>> {
        if let Some(hit) = self.by_path.get(path) {
            return hit.clone();
        }
        let read = std::fs::read_to_string(path).ok().map(|text| {
            let alike = self.by_len.entry(text.len()).or_default();
            if let Some(same) = alike.iter().find(|r| *r.text == *text) {
                return same.clone();
            }
            let read = Rc::new(read(text));
            alike.push(read.clone());
            read
        });
        self.by_path.insert(path.to_path_buf(), read.clone());
        read
    }

    /// The file at `path` as already read.
    pub(super) fn cached(&self, path: &Path) -> Option<&Read> {
        self.by_path.get(path)?.as_deref()
    }
}

fn read(text: String) -> Read {
    let (scratch, stmts) = match super::parse_apart(&text) {
        Ok(parsed) => parsed,
        Err(e) => {
            return Read {
                text,
                declared: Err(e),
                faces: None,
                types: None,
            };
        }
    };
    let types = types_of(&scratch, stmts.clone());
    let declared = super::declared(stmts);
    let mut faces = declared.as_ref().ok().map(|d| d.faces.clone());
    faces.iter_mut().for_each(|f| f.sort());
    Read {
        text,
        declared,
        faces,
        types: Some(types),
    }
}

/// The type declarations of `stmts`, parsed into `scratch`.
fn types_of(scratch: &Ast, stmts: Vec<Stmt>) -> Types {
    let mut decls = Vec::new();
    for s in stmts {
        match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => super::push_types(*inner, &mut decls),
            s => super::push_types(s, &mut decls),
        }
    }
    let mut out = Types::new();
    for d in decls {
        if let Stmt::TypeDecl {
            name,
            type_params,
            fields,
            ..
        } = d
        {
            let (shape, anns) = out.entry(name).or_default();
            shape.push_str(&format!("{type_params:?} {fields:?};"));
            anns.extend(fields.into_iter().map(|(_, ann)| ann));
        }
    }
    let optional = &scratch.optional_members;
    for (name, (shape, _)) in out.iter_mut() {
        let marked = |set: &HashSet<(String, PropKey)>| {
            let mut keys: Vec<String> = (set.iter())
                .filter(|(owner, _)| owner == name)
                .map(|(_, k)| format!("{k:?}"))
                .collect();
            keys.sort();
            keys
        };
        let literal = scratch.literal_type_decls.get(name);
        let all = marked(&optional.all);
        let plain = marked(&optional.plain);
        shape.push_str(&format!(" {all:?} {plain:?} {literal:?}"));
    }
    out
}
