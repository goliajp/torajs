//! §13.3.12 ImportMeta: each module's `import.meta` is one ordinary
//! object, made the first time the module evaluates `import.meta` and
//! the same object at every later evaluation. The parser reads
//! `import.meta` as a call of [`IMPORT_META`]; [`bind`] renames those
//! calls in one module to an accessor of that module's own and defines
//! the accessor beside the module's statements. Only a module that
//! spells `import.meta` gets one.
//!
//! HostGetImportMetaProperties gives the object the properties bun
//! gives it, from the module's file as the compiler reads it: `url`,
//! `main` (whether the module is the program's entry), `dir` /
//! `dirname`, `file`, and `filename` / `path`. Each is an own data
//! property of an object whose [[Prototype]] is null, as for any
//! object HostFinalizeImportMeta leaves alone. `url` is the path's
//! `file:` URL, which the runtime encodes.

use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Expr, Stmt};

/// The name the parser calls for `import.meta`. The double-underscore
/// prefix is reserved, so no user binding answers it.
pub(crate) const IMPORT_META: &str = "__torajs_import_meta";

/// Whether an expression from `from` on spells an `import.meta` no
/// module has bound: eval code is Script code, where it is an early
/// SyntaxError (§13.3.12.1).
pub(crate) fn spelled_since(ast: &Ast, from: usize) -> bool {
    ast.import_meta_present
        && (ast.exprs[from..])
            .iter()
            .any(|e| matches!(e, Expr::Ident(n) if n == IMPORT_META))
}

/// [`bind`] for the program's entry, before anything else joins its
/// arena; a program read from stdin is a module named `[stdin]`.
pub(super) fn bind_entry(ast: &mut Ast, base_dir: &Path, entry: Option<&Path>) {
    let module = || {
        entry.map_or(base_dir.join("[stdin]"), |p| {
            p.canonicalize().unwrap_or(p.into())
        })
    };
    let mut stmts = std::mem::take(&mut ast.stmts);
    bind(ast, 0..ast.exprs.len(), &mut stmts, module, true);
    ast.stmts = stmts;
}

/// Give the module at `module()`, whose expressions are `exprs` and
/// whose statements are `stmts`, its own `import.meta`, when it spells
/// one. `main` holds for the program's entry.
pub(super) fn bind(
    ast: &mut Ast,
    exprs: Range<usize>,
    stmts: &mut Vec<Stmt>,
    module: impl FnOnce() -> PathBuf,
    main: bool,
) {
    if !ast.import_meta_present {
        return;
    }
    let sites: Vec<usize> = exprs
        .filter(|&i| matches!(&ast.exprs[i], Expr::Ident(n) if n == IMPORT_META))
        .collect();
    if sites.is_empty() {
        return;
    }
    // one name per module file: every walk of the module reaches the
    // same accessor
    let module = module();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    module.hash(&mut h);
    let name = format!("{IMPORT_META}_{:016x}", h.finish());
    for i in sites {
        ast.exprs[i] = Expr::Ident(name.clone());
    }
    let src = accessor_source(&name, &module, main);
    let decls = crate::parser::entry::synth::parse_synth_source(ast, &src)
        .expect("import.meta accessor parse");
    stmts.splice(0..0, decls);
}

/// The accessor and the binding that holds its object once made. A
/// `var` and a function declaration both hoist, so a call that reaches
/// the module before its body runs (through an import cycle) still
/// finds the accessor and makes the object then.
fn accessor_source(name: &str, module: &Path, main: bool) -> String {
    let path = module.to_string_lossy();
    let dir = module.parent().map(|d| d.to_string_lossy());
    let dir = dir.as_deref().unwrap_or("");
    let file = module.file_name().map(|f| f.to_string_lossy());
    let file = file.as_deref().unwrap_or("");
    let (path, dir, file) = (js_string(&path), js_string(dir), js_string(file));
    let url_of = crate::ssa_lower_call_class_synth::import_meta::URL;
    format!(
        "var {name}_object: any;\n\
         function {name}(): any {{\n\
         if ({name}_object === undefined) {{\n\
         {name}_object = {{ __proto__: null, url: {url_of}({path}), main: {main}, dir: {dir}, \
         dirname: {dir}, file: {file}, filename: {path}, path: {path} }};\n\
         }}\n\
         return {name}_object;\n\
         }}\n"
    )
}

/// `s` as a double-quoted JavaScript string literal.
fn js_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_literal_escapes_what_a_literal_cannot_hold() {
        assert_eq!(js_string("a\"b\\c\n"), "\"a\\\"b\\\\c\\u000a\"");
    }
}
