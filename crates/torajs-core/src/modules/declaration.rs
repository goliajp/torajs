//! A JavaScript module's declaration file: the types TypeScript gives
//! its exports.
//!
//! A declared type changes no value and no binding. The checker holds
//! a call of a declared function to the declared signature, as tsc
//! does (`Ast::declared_fn_faces`); everything else, the lowering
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
//! Which file declares a module, of TypeScript's `bundler` order: the
//! `"types"` / `"typings"` of a package without `"exports"` whose main
//! entry the module is, else the module's sibling `.d.ts` / `.d.mts`
//! / `.d.cts`. The `types` export condition, `@types` packages and
//! `typesVersions` are not read yet.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use torajs_resolve::{PackageJson, Resolver};

use crate::ast::{Ast, Stmt};
use crate::{lexer, parser};

/// A module's declared types, by the name of the declaration in the
/// module, as annotations.
pub(super) type Faces = HashMap<String, String>;

/// The declaration file of the JavaScript module `js`, if it has one.
pub(super) fn declaration_for(js: &Path) -> Option<PathBuf> {
    let ext = match js.extension()?.to_str()? {
        "js" => "d.ts",
        "mjs" => "d.mts",
        "cjs" => "d.cts",
        _ => return None,
    };
    package_types(js).or_else(|| Some(js.with_extension(ext)).filter(|p| p.is_file()))
}

/// The `"types"` of the nearest package, when `js` is its main entry
/// and the package has no `"exports"`.
fn package_types(js: &Path) -> Option<PathBuf> {
    let dir = js
        .ancestors()
        .skip(1)
        .find(|d| d.join("package.json").is_file())?;
    let text = std::fs::read_to_string(dir.join("package.json")).ok()?;
    let pkg = PackageJson::parse(&text).ok()?;
    let types = pkg.types()?;
    if pkg.exports().is_some() {
        return None;
    }
    let fs = super::resolve_path::HostFs;
    let main = Resolver::new(&fs, &[]).load_path(&format!("{}/", dir.to_str()?))?;
    let same = Path::new(&main).canonicalize().ok()? == js.canonicalize().ok()?;
    same.then(|| dir.join(types))
}

/// The faces the declaration file of `js` gives the declarations of
/// `lib`, the module's statements, whose exports the file's type
/// declarations join. Empty, and `lib` untouched, when there is no file
/// or this reader does not understand it.
pub(super) fn faces_for(
    ast: &mut Ast,
    lib: &mut Vec<Stmt>,
    js: &Path,
    closure_paths: &mut HashSet<PathBuf>,
    closure_files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Faces {
    let Some(dts) = declaration_for(js) else {
        return Faces::new();
    };
    let Ok(text) = std::fs::read_to_string(&dts) else {
        return Faces::new();
    };
    let declared = read_declarations(&text);
    // a file read as absent still keys the build: a fix to it changes
    // what the program means
    if closure_paths.insert(dts.clone()) {
        closure_files.push((dts, text.as_bytes().to_vec()));
    }
    let Ok(declared) = declared else {
        return Faces::new();
    };
    let faces = by_local(lib, declared.faces);
    if declared.types {
        lib.extend(type_decls(ast, &text).into_iter().map(exported));
    }
    faces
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
                (ast.declared_fn_faces).insert(name.clone(), face.clone());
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
/// so a file read as absent leaves no trace in it.
pub(super) fn read_declarations(text: &str) -> Result<Declared, String> {
    let dialect = parser::Dialect::Dts;
    let tokens = lexer::tokenize_as(text, false, dialect)?;
    let mut scratch = Ast::default();
    let at = parser::parse_into_as(text, &tokens, &mut scratch, dialect)?;
    declared(scratch.stmts.drain(at..).collect())
}

/// The type declarations of the declaration file `text`, parsed into the
/// program's arena (a type declaration keeps side tables there).
fn type_decls(ast: &mut Ast, text: &str) -> Vec<Stmt> {
    let dialect = parser::Dialect::Dts;
    let Ok(tokens) = lexer::tokenize_as(text, false, dialect) else {
        return Vec::new();
    };
    let expr_offset = ast.exprs.len();
    let Ok(at) = parser::parse_into_as(text, &tokens, ast, dialect) else {
        return Vec::new();
    };
    // spans index the entry's source text, not this file's
    for sp in ast.expr_spans[expr_offset..].iter_mut() {
        *sp = lexer::Span { start: 0, end: 0 };
    }
    let mut out = Vec::new();
    for s in ast.stmts.drain(at..) {
        match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => push_types(*inner, &mut out),
            s => push_types(s, &mut out),
        }
    }
    out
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
            }            _ => Err("a statement a declaration file reader does not carry".into()),
        }
    }
}

/// Whether the annotation `ann` names no type but a primitive one: a
/// named type would resolve against the importer's own declarations,
/// not the declaration file's.
fn primitive_only(ann: &str) -> bool {
    const KNOWN: &[&str] = &[
        "number",
        "string",
        "boolean",
        "bigint",
        "symbol",
        "any",
        "unknown",
        "void",
        "undefined",
        "null",
        "never",
        "__fn",
        "__rest",
        "__nullable",
    ];
    !ann.contains(['"', '\'', '`'])
        && ann
            .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
            .all(|w| w.is_empty() || KNOWN.contains(&w))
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
    }
}

#[cfg(test)]
#[path = "declaration_tests.rs"]
mod tests;
