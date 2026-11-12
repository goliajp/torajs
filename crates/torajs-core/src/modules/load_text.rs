//! A request carrying `with { type: "text" }` names a text module
//! (import-text proposal, CreateTextModule): a synthetic module whose
//! one export, `default`, is the file's text, UTF-8 decoded
//! (CreateDefaultExportSyntheticModule). The file is read at compile
//! time, whatever its extension, and never parsed.
//!
//! The module map keys a module on its file AND its type, so the same
//! file imported as source and as text is two modules. Every resolver
//! site asks for a module by its request's specifier alone, so a text
//! request carries its type in the specifier ([`mark`]): the resolver
//! answers it with the file's path plus a suffix no file path can hold
//! ([`module_path`]), and that path is the text module's identity
//! everywhere a path keys a module.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::deconflict;
use crate::ast::{Ast, Expr, Stmt};

/// What a marked specifier starts with. No file path holds a NUL, so
/// no specifier that names a file starts with it.
const MARK: &str = "\0text:";

/// What a text module's path ends with, after its file's path.
const SUFFIX: &str = "\0text";

/// Mark the specifier of every request among `stmts` that asks for a
/// text module.
pub(super) fn mark(stmts: &mut [Stmt]) {
    for s in stmts {
        let (source, attributes) = match s {
            Stmt::ImportDecl {
                source,
                attributes,
                type_only: false,
                ..
            } => (source, attributes),
            Stmt::ExportDecl {
                source: Some(source),
                attributes,
                type_only: false,
                ..
            } => (source, attributes),
            _ => continue,
        };
        if attributes.iter().any(|(k, v)| k == "type" && v == "text") && !source.starts_with(MARK) {
            source.insert_str(0, MARK);
        }
    }
}

/// The specifier a marked one wraps, when `source` is marked.
pub(super) fn request(source: &str) -> Option<&str> {
    source.strip_prefix(MARK)
}

/// The text module of the file at `file`.
pub(super) fn module_path(file: PathBuf) -> PathBuf {
    let mut path = file.into_os_string();
    path.push(SUFFIX);
    PathBuf::from(path)
}

/// The file a text module's path reads, when `path` is one.
fn file_of(path: &Path) -> Option<&Path> {
    path.to_str()?.strip_suffix(SUFFIX).map(Path::new)
}

/// [`load_lib_section`](super::load_lib::load_lib_section) for a text
/// module: `None` when `path` is not one.
/// The statements of a text section, the next id, its file and the library table delta.
type TextSection = (Vec<Stmt>, usize, PathBuf, deconflict::LibTableDelta);

pub(super) fn load_text_section(
    ast: &mut Ast,
    path: &Path,
    closure_paths: &mut HashSet<PathBuf>,
    closure_files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Option<Result<TextSection, String>> {
    let file = file_of(path)?;
    let src = match std::fs::read(file) {
        Ok(src) => src,
        Err(e) => return Some(Err(format!("import {}: {e}", file.display()))),
    };
    // UTF-8 decode: a byte order mark goes, bad bytes become U+FFFD
    let text = String::from_utf8_lossy(&src);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_string();
    let lib_expr_offset = ast.exprs.len();
    let default = ast.add_expr(Expr::String(text.into()));
    if closure_paths.insert(file.to_path_buf()) {
        closure_files.push((file.to_path_buf(), src));
    }
    let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let section = vec![Stmt::ExportDecl {
        inner: None,
        named: Vec::new(),
        default_expr: Some(default),
        source: None,
        star: None,
        type_only: false,
        type_named: Vec::new(),
        attributes: Vec::new(),
    }];
    Some(Ok((
        section,
        lib_expr_offset,
        dir,
        deconflict::LibTableDelta::default(),
    )))
}

#[cfg(test)]
mod tests {
    use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

    /// `resolve_imports` over an entry `src` beside the given files.
    fn link(tag: &str, src: &str, files: &[(&str, &[u8])]) -> Result<(), String> {
        let dir =
            std::env::temp_dir().join(format!("torajs-text-mod-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, bytes) in files {
            std::fs::write(dir.join(name), bytes).unwrap();
        }
        let entry = dir.join("main.ts");
        std::fs::write(&entry, src).unwrap();
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        let out = resolve_imports(&mut ast, &dir, Some(&entry), DEFAULT_CONDITIONS).map(|_| ());
        std::fs::remove_dir_all(&dir).unwrap();
        out
    }

    #[test]
    fn a_text_request_reads_any_file() {
        let src = "import t from \"./a.png\" with { type: \"text\" };\nconsole.log(t);\n";
        link("png", src, &[("a.png", b"\x89PNG")]).unwrap();
    }

    #[test]
    fn a_file_is_a_text_module_beside_its_source_module() {
        let src = "import t from \"./a.ts\" with { type: \"text\" };\n\
                   import { b } from \"./a.ts\";\nconsole.log(t, b);\n";
        link("both", src, &[("a.ts", b"export const b = 1;\n")]).unwrap();
    }

    #[test]
    fn a_text_module_has_no_named_export() {
        let src = "import { a } from \"./a.txt\" with { type: \"text\" };\nconsole.log(a);\n";
        link("named", src, &[("a.txt", b"a")]).unwrap_err();
    }
}
