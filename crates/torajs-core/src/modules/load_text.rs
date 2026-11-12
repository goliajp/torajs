//! A request carrying `with { type: "text" }` names a text module
//! (import-text proposal, CreateTextModule): a synthetic module whose
//! one export, `default`, is the file's text, UTF-8 decoded
//! (CreateDefaultExportSyntheticModule). A request carrying `with {
//! type: "bytes" }` names a bytes module (import-bytes proposal,
//! CreateBytesModule): its `default` is a Uint8Array over an immutable
//! ArrayBuffer holding the file's bytes. Either way the file is read at
//! compile time, whatever its extension, and never parsed.
//!
//! The module map keys a module on its file AND its type, so the same
//! file imported as source, as text and as bytes is three modules.
//! Every resolver site asks for a module by its request's specifier
//! alone, so a text or bytes request carries its type in the specifier
//! ([`mark`]): the resolver answers it with the file's path plus a
//! suffix no file path can hold ([`module_path`]), and that path is the
//! synthetic module's identity everywhere a path keys a module. The
//! default export is bound once, so every importer of one bytes module
//! sees the same Uint8Array.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::deconflict;
use crate::ast::{Ast, Expr, ExprId, Stmt};

/// The two module types whose module is synthesized from a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Synthetic {
    Text,
    Bytes,
}

impl Synthetic {
    const ALL: [Synthetic; 2] = [Synthetic::Text, Synthetic::Bytes];

    pub(super) fn of_type(value: &str) -> Option<Synthetic> {
        match value {
            "text" => Some(Synthetic::Text),
            "bytes" => Some(Synthetic::Bytes),
            _ => None,
        }
    }

    /// The `type` attribute's value that asks for this module type.
    pub(super) fn type_name(self) -> &'static str {
        match self {
            Synthetic::Text => "text",
            Synthetic::Bytes => "bytes",
        }
    }

    /// What a marked specifier starts with. No file path holds a NUL,
    /// so no specifier that names a file starts with it.
    fn mark(self) -> &'static str {
        match self {
            Synthetic::Text => "\0text:",
            Synthetic::Bytes => "\0bytes:",
        }
    }

    /// What the module's path ends with, after its file's path.
    fn suffix(self) -> &'static str {
        match self {
            Synthetic::Text => "\0text",
            Synthetic::Bytes => "\0bytes",
        }
    }
}

/// Mark the specifier of every request among `stmts` that asks for a
/// text or bytes module.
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
        let kind = attributes
            .iter()
            .find(|(k, _)| k == "type")
            .and_then(|(_, v)| Synthetic::of_type(v));
        if let Some(kind) = kind
            && request_kind(source).is_none()
        {
            source.insert_str(0, kind.mark());
        }
    }
}

/// `spec` as a request for a `kind` module.
pub(super) fn marked(kind: Synthetic, spec: &str) -> String {
    format!("{}{spec}", kind.mark())
}

/// The module type and the specifier a marked one wraps, when `source`
/// is marked.
pub(super) fn request_kind(source: &str) -> Option<(Synthetic, &str)> {
    Synthetic::ALL
        .into_iter()
        .find_map(|k| source.strip_prefix(k.mark()).map(|inner| (k, inner)))
}

/// The specifier a marked one wraps, when `source` is marked.
pub(super) fn request(source: &str) -> Option<&str> {
    request_kind(source).map(|(_, inner)| inner)
}

/// The `kind` module of the file at `file`.
pub(super) fn module_path(kind: Synthetic, file: PathBuf) -> PathBuf {
    let mut path = file.into_os_string();
    path.push(kind.suffix());
    PathBuf::from(path)
}

/// The module type and the file a synthetic module's path reads, when
/// `path` is one.
fn file_of(path: &Path) -> Option<(Synthetic, &Path)> {
    let s = path.to_str()?;
    Synthetic::ALL
        .into_iter()
        .find_map(|k| s.strip_suffix(k.suffix()).map(|f| (k, Path::new(f))))
}

/// The statements of a text or bytes section, the next id, its file
/// and the library table delta.
type TextSection = (Vec<Stmt>, usize, PathBuf, deconflict::LibTableDelta);

/// [`load_lib_section`](super::load_lib::load_lib_section) for a text
/// or bytes module: `None` when `path` is neither.
pub(super) fn load_text_section(
    ast: &mut Ast,
    path: &Path,
    closure_paths: &mut HashSet<PathBuf>,
    closure_files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Option<Result<TextSection, String>> {
    let (kind, file) = file_of(path)?;
    let src = match std::fs::read(file) {
        Ok(src) => src,
        Err(e) => return Some(Err(format!("import {}: {e}", file.display()))),
    };
    let lib_expr_offset = ast.exprs.len();
    let default = match kind {
        Synthetic::Text => {
            // UTF-8 decode: a byte order mark goes, bad bytes become U+FFFD
            let text = String::from_utf8_lossy(&src);
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_string();
            ast.add_expr(Expr::String(text.into()))
        }
        Synthetic::Bytes => bytes_default(ast, &src),
    };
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

/// CreateBytesModule's default export over the file's bytes:
/// `new Uint8Array(Uint8Array.fromBase64("…").buffer.transferToImmutable())`.
/// The bytes travel as a base64 string literal; `fromBase64` decodes
/// them into a fresh buffer once, at module evaluation, and
/// `transferToImmutable` takes that buffer's byte store over without a
/// copy (same length, fixed-length source). A program with no bytes
/// import builds none of this.
fn bytes_default(ast: &mut Ast, bytes: &[u8]) -> ExprId {
    let b64 = torajs_buffer::uint8array_codec::encode_base64(bytes, false, false);
    let b64 = String::from_utf8(b64).expect("base64 is ASCII");
    let lit = ast.add_expr(Expr::String(b64.into()));
    let u8a = ast.add_expr(Expr::Ident("Uint8Array".to_string()));
    let from = member(ast, u8a, "fromBase64");
    let decoded = ast.add_expr(Expr::Call {
        callee: from,
        args: vec![lit],
    });
    let buffer = member(ast, decoded, "buffer");
    let transfer = member(ast, buffer, "transferToImmutable");
    let frozen = ast.add_expr(Expr::Call {
        callee: transfer,
        args: Vec::new(),
    });
    ast.add_expr(Expr::New {
        class_name: "Uint8Array".to_string(),
        args: vec![frozen],
        type_args: Vec::new(),
    })
}

fn member(ast: &mut Ast, obj: ExprId, name: &str) -> ExprId {
    ast.add_expr(Expr::Member {
        obj,
        name: name.to_string(),
    })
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
    fn a_file_is_three_modules_by_type() {
        let src = "import t from \"./a.js\" with { type: \"text\" };\n\
                   import b from \"./a.js\" with { type: \"bytes\" };\n\
                   import { c } from \"./a.js\";\nconsole.log(t, b, c);\n";
        link("three", src, &[("a.js", b"export const c = 1;\n")]).unwrap();
    }

    #[test]
    fn a_bytes_module_has_no_named_export() {
        let src = "import { a } from \"./a.bin\" with { type: \"bytes\" };\nconsole.log(a);\n";
        link("bnamed", src, &[("a.bin", b"\x00\xff")]).unwrap_err();
    }

    #[test]
    fn marks_and_suffixes_name_one_type_each() {
        use super::{Synthetic, file_of, module_path, request_kind};
        assert_eq!(
            request_kind("\0bytes:./a.png"),
            Some((Synthetic::Bytes, "./a.png"))
        );
        assert_eq!(request_kind("\0text:./a"), Some((Synthetic::Text, "./a")));
        assert_eq!(request_kind("./a"), None);
        let p = module_path(Synthetic::Bytes, "/d/a.txt".into());
        assert_eq!(
            file_of(&p),
            Some((Synthetic::Bytes, std::path::Path::new("/d/a.txt")))
        );
        assert_eq!(file_of(std::path::Path::new("/d/a.txt")), None);
    }

    #[test]
    fn a_text_module_has_no_named_export() {
        let src = "import { a } from \"./a.txt\" with { type: \"text\" };\nconsole.log(a);\n";
        link("named", src, &[("a.txt", b"a")]).unwrap_err();
    }
}
