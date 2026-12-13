//! A JavaScript module's declaration file: the types TypeScript gives
//! its exports.
//!
//! A declared type changes no value and no binding. The checker holds
//! a call of a declared function to the declared signature, as tsc
//! does (`Ast::declared_faces`); everything else, the lowering
//! included, reads the module exactly as it reads it without the file.
//! The file's type declarations join the module's exports, so an
//! importer can name them.
//!
//! A file this reader does not understand in full (a syntax it does not
//! parse, `declare module` / `global` / `namespace`, an import, a
//! re-export, a default export, a class or an enum) is read as absent:
//! TypeScript would give the module types, but nothing here can say
//! which, and a missing declaration is never an error.
//!
//! Which file declares a module is read as tsc reads it, per specifier
//! that names it (`asked`, `locate`). A module its specifiers read apart
//! has no faces, and only the types all its files declare alike
//! (`Chosen`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::ast::optional_members::OptionalMembers;
use crate::ast::{Ast, Stmt};
use crate::{lexer, parser};

pub(super) mod asked;
mod chosen;
mod locate;
mod primitive;
mod read;
pub(super) use chosen::{Chosen, Declaration};
use locate::declaration_for;
use primitive::primitive_only;

/// Whether `path` is a JavaScript module, one tsc checks no call in.
pub(super) fn is_javascript(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e, "js" | "mjs" | "cjs" | "jsx"))
}

/// A module's declared types, by the name of the declaration in the
/// module, as annotations.
pub(super) type Faces = HashMap<String, String>;

/// The faces the declaration file of a module gives the declarations
/// of `lib`, the module's statements, whose exports the file's type
/// declarations join. Empty, and `lib` untouched, when there is no file
/// or this reader does not understand it; empty when the file's faces
/// hold no call.
pub(super) fn faces_for(
    ast: &mut Ast,
    lib: &mut Vec<Stmt>,
    declaration: Option<Declaration<'_>>,
    closure_paths: &mut HashSet<PathBuf>,
    closure_files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> (Faces, Option<usize>) {
    let Some(Declaration {
        file: dts,
        faces,
        read,
    }) = declaration
    else {
        return (Faces::new(), None);
    };
    // a file read as absent still keys the build: a fix to it changes
    // what the program means
    if closure_paths.insert(dts.to_path_buf()) {
        closure_files.push((dts.to_path_buf(), read.text.as_bytes().to_vec()));
    }
    let Ok(declared) = &read.declared else {
        return (Faces::new(), None);
    };
    let faces = if faces {
        by_local(lib, declared.faces.clone())
    } else {
        Faces::new()
    };
    let marked = if declared.types {
        let start = lib.len();
        let (types, marked) = type_decls(ast, &read.text);
        lib.extend(types.into_iter().map(exported));
        marked.then_some(start)
    } else {
        None
    };
    (faces, marked)
}

/// Every name a module landed a declaration under that the module's
/// declaration file types: its face, for the checker.
pub(super) fn land_faces(
    ast: &mut Ast,
    faces: &HashMap<PathBuf, Faces>,
    landed: &HashMap<PathBuf, HashMap<String, String>>,
) {
    for (path, faces) in faces {
        let Some(landed) = landed.get(path) else {
            continue;
        };
        for (local, face) in faces {
            if let Some(name) = landed.get(local) {
                (ast.declared_faces.fns).insert(name.clone(), face.clone());
            }
        }
    }
}

/// What a declaration file says, when this reader understands all of it.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Declared {
    /// each export the file types, with the type
    pub(super) faces: Vec<(String, String)>,
    /// whether the file declares a type
    pub(super) types: bool,
}

/// Parse the declaration file `text` apart from the program's arena,
/// so a file read as absent leaves no trace in it: the arena, and the
/// file's statements.
fn parse_apart(text: &str) -> Result<(Ast, Vec<Stmt>), String> {
    let dialect = parser::Dialect::Dts;
    let tokens = lexer::tokenize_as(text, false, dialect)?;
    let mut scratch = Ast::default();
    let at = parser::parse_into_as(text, &tokens, &mut scratch, dialect)?;
    let stmts = scratch.stmts.split_off(at);
    Ok((scratch, stmts))
}

/// The type declarations of the declaration file `text`, parsed into the
/// program's arena (a type declaration keeps side tables there).
fn type_decls(ast: &mut Ast, text: &str) -> (Vec<Stmt>, bool) {
    let dialect = parser::Dialect::Dts;
    let Ok(tokens) = lexer::tokenize_as(text, false, dialect) else {
        return (Vec::new(), false);
    };
    let (expr_offset, types_at) = (ast.exprs.len(), ast.type_ann_spans.len());
    let (parsed, marked) = OptionalMembers::defer_types(ast, |ast| {
        parser::parse_into_as(text, &tokens, ast, dialect)
    });
    let Ok(at) = parsed else {
        return (Vec::new(), false);
    };
    // spans index the program's source text, not this file's
    ast.expr_spans[expr_offset..].fill(lexer::Span { start: 0, end: 0 });
    ast.type_ann_spans.truncate(types_at);
    let mut out = Vec::new();
    for s in ast.stmts.drain(at..) {
        match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => push_types(*inner, &mut out),
            s => push_types(s, &mut out),
        }
    }
    (out, marked)
}

fn push_types(s: Stmt, out: &mut Vec<Stmt>) {
    match s {
        Stmt::Multi(v) => v.into_iter().for_each(|s| push_types(s, out)),
        s @ Stmt::TypeDecl { .. } => out.push(s),
        _ => {}
    }
}

/// The declarations `decls` of a declaration file: what they type, or
/// `Err` for a statement this reader does not carry. A name declared
/// more than once (an overloaded function) or by a generic signature
/// has no type here, nor has one whose type names any but a primitive
/// type.
fn declared(decls: Vec<Stmt>) -> Result<Declared, String> {
    let mut d = Reader::default();
    for s in decls {
        match s {
            Stmt::ExportDecl {
                inner: Some(inner),
                named,
                default_expr: None,
                source: None,
                star: None,
                ..
            } if named.is_empty() => d.declare(*inner, true)?,
            Stmt::ExportDecl {
                inner: None,
                named,
                default_expr: None,
                source: None,
                star: None,
                type_named,
                ..
            } => {
                for (orig, alias) in named.into_iter().chain(type_named) {
                    let export = alias.unwrap_or_else(|| orig.clone());
                    if orig == "default" || export == "default" {
                        return Err("a default export".into());
                    }
                    d.exports.push((export, orig));
                }
            }
            s => d.declare(s, false)?,
        }
    }
    let faces = (d.exports.into_iter())
        .filter_map(|(export, l)| Some((export, d.local.get(&l)?.clone()?)))
        .filter(|(_, ann)| primitive_only(ann))
        .collect();
    Ok(Declared {
        faces,
        types: d.types,
    })
}

#[derive(Default)]
struct Reader {
    /// each declared name's type; `None` when it has no single one
    local: HashMap<String, Option<String>>,
    /// each export, with the declared name it hands on
    exports: Vec<(String, String)>,
    types: bool,
}

impl Reader {
    fn declare(&mut self, s: Stmt, exported: bool) -> Result<(), String> {
        match s {
            Stmt::Multi(v) => v.into_iter().try_for_each(|s| self.declare(s, exported)),
            Stmt::AmbientDecl { name, type_ann } => {
                if exported {
                    self.exports.push((name.clone(), name.clone()));
                }
                let seen = self.local.contains_key(&name);
                self.local.insert(name, if seen { None } else { type_ann });
                Ok(())
            }
            Stmt::TypeDecl { .. } => {
                self.types = true;
                Ok(())
            }
            _ => Err("a statement a declaration file reader does not carry".into()),
        }
    }
}

/// The faces `faces` (by export name) by the name of the declaration of
/// `lib` each export hands on; an export `lib` does not make, or two
/// faces of one declaration that differ, type nothing.
fn by_local(lib: &[Stmt], faces: Vec<(String, String)>) -> Faces {
    if faces.is_empty() {
        return Faces::new();
    }
    let (primary, others) = super::export_faces::collect_bare_exports(lib, &HashSet::new(), false);
    let mut local_of: HashMap<String, String> = HashMap::new();
    for s in lib {
        if let Stmt::ExportDecl { inner: Some(d), .. } = s {
            for n in names(d) {
                local_of.insert(n.clone(), n);
            }
        }
    }
    for (orig, face) in &primary {
        local_of.insert(face.clone(), orig.clone());
        for other in others.get(face).into_iter().flatten() {
            local_of.insert(other.clone(), orig.clone());
        }
    }
    let mut out: HashMap<String, Option<String>> = HashMap::new();
    for (export, face) in faces {
        let Some(local) = local_of.get(&export) else {
            continue;
        };
        out.entry(local.clone())
            .and_modify(|f| {
                if f.as_ref() != Some(&face) {
                    *f = None;
                }
            })
            .or_insert(Some(face));
    }
    out.into_iter().filter_map(|(l, f)| Some((l, f?))).collect()
}

/// The names a module declaration declares.
fn names(s: &Stmt) -> Vec<String> {
    match s {
        Stmt::Multi(v) => v.iter().flat_map(names).collect(),
        s => super::decl_name(s).into_iter().collect(),
    }
}

fn exported(s: Stmt) -> Stmt {
    Stmt::ExportDecl {
        inner: Some(Box::new(s)),
        named: Vec::new(),
        default_expr: None,
        source: None,
        star: None,
        type_only: false,
        type_named: Vec::new(),
        attributes: Vec::new(),
    }
}

#[cfg(test)]
#[path = "declaration_tests.rs"]
mod tests;
