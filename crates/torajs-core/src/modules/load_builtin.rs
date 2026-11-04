//! A built-in module (`fs`, `fs/promises`) as a module record the
//! resolver loads like any other: its source is synthesized here, one
//! `export function` per export whose body forwards to the runtime
//! namespace, plus the module object as its default export. The
//! importer then binds, re-exports and passes these functions around
//! as ordinary values; a direct call still lowers straight to the
//! runtime helper (`ast::lower_builtin_wrapper_calls`). `fs` also
//! exports `promises`, the default export of `fs/promises` itself, so
//! `fs.promises` and that module's object are one object.
//!
//! The namespace a body reads is spelled with the reserved `__torajs_`
//! prefix: a program's own `fs` binding (an `import * as fs from "fs"`
//! among them) must not capture it.

use std::path::{Path, PathBuf};

/// The reserved spellings of the `fs` / `fs/promises` runtime
/// namespaces, which the wrapper bodies of a built-in module read
/// (`builtin_source`): a program binding named `fs` never
/// shadows them.
pub(crate) const RESERVED_FS: &str = "__torajs_fs";
pub(crate) const RESERVED_FS_PROMISES: &str = "__torajs_fs_promises";

/// The runtime namespace a reserved spelling reads. Only the reserved
/// spellings reach one: in a module `fs` is no global binding, so a
/// program that never imports the module reads an unresolvable
/// reference there.
pub(crate) fn builtin_namespace(name: &str) -> Option<&'static str> {
    match name {
        RESERVED_FS => Some("fs"),
        RESERVED_FS_PROMISES => Some("fs_promises"),
        _ => None,
    }
}

/// The [`NS_OBJECT_IDENTS`] entry the ident `name` reads, if any.
///
/// [`NS_OBJECT_IDENTS`]: crate::check_type_of_ident::NS_OBJECT_IDENTS
pub(crate) fn ns_object_ident(name: &str) -> Option<&'static str> {
    if let Some(ns) = builtin_namespace(name) {
        return Some(ns);
    }
    (crate::check_type_of_ident::NS_OBJECT_IDENTS.iter())
        .find(|&&n| n == name && !matches!(n, "fs" | "fs_promises"))
        .copied()
}

/// The prefix of the virtual path a built-in module loads under; no
/// absolute file path starts with it.
const SCHEME: &str = "node:";

/// One export: its name, its parameters and its return type.
type Export = (&'static str, &'static [&'static str], &'static str);

const FS: &[Export] = &[
    ("readFileSync", &["path"], "string"),
    ("writeFileSync", &["path", "data"], "void"),
    ("appendFileSync", &["path", "data"], "void"),
    ("unlinkSync", &["path"], "void"),
    ("mkdirSync", &["path"], "void"),
    ("existsSync", &["path"], "boolean"),
    ("readdirSync", &["path"], "string[]"),
];

const FS_PROMISES: &[Export] = &[
    ("readFile", &["path"], "Promise<string>"),
    ("writeFile", &["path", "data"], "Promise<void>"),
    ("appendFile", &["path", "data"], "Promise<void>"),
    ("unlink", &["path"], "Promise<void>"),
    ("mkdir", &["path"], "Promise<void>"),
    ("exists", &["path"], "Promise<boolean>"),
    ("readdir", &["path"], "Promise<string[]>"),
];

/// A built-in module's namespace, its function exports, and its other
/// exports: each a name and the built-in module whose default export
/// it is.
type Table = (
    &'static str,
    &'static [Export],
    &'static [(&'static str, &'static str)],
);

fn table(name: &str) -> Option<Table> {
    match name {
        "fs" => Some((RESERVED_FS, FS, &[("promises", "fs/promises")])),
        "fs/promises" => Some((RESERVED_FS_PROMISES, FS_PROMISES, &[])),
        _ => None,
    }
}

/// The virtual path of the built-in module `name` (`fs`, without the
/// `node:` scheme), when tr implements it.
pub(super) fn builtin_module_path(name: &str) -> Option<PathBuf> {
    table(name).map(|_| PathBuf::from(format!("{SCHEME}{name}")))
}

/// Whether `path` is a built-in module's virtual path.
pub(super) fn is_builtin(path: &Path) -> bool {
    (path.to_str())
        .and_then(|p| p.strip_prefix(SCHEME))
        .is_some_and(|name| table(name).is_some())
}

/// The synthesized source of the module at `path`, when the path is a
/// built-in module's.
pub(super) fn builtin_source(path: &Path) -> Option<String> {
    let (ns, exports, reexports) = table(path.to_str()?.strip_prefix(SCHEME)?)?;
    let mut src = String::new();
    for (name, module) in reexports {
        src.push_str(&format!(
            "import {name} from \"{module}\";\nexport {{ {name} }};\n"
        ));
    }
    for (name, params, ret) in exports {
        let typed: Vec<String> = params.iter().map(|p| format!("{p}: string")).collect();
        let call = format!("{ns}.{name}({})", params.join(", "));
        let body = match *ret {
            "void" => format!("{call};"),
            _ => format!("return {call};"),
        };
        src.push_str(&format!(
            "export function {name}({}): {ret} {{ {body} }}\n",
            typed.join(", ")
        ));
    }
    let fields: Vec<String> = (exports.iter().map(|(name, ..)| name))
        .chain(reexports.iter().map(|(name, _)| name))
        .map(|name| format!("{name}: {name}"))
        .collect();
    src.push_str(&format!("export default {{ {} }};\n", fields.join(", ")));
    Some(src)
}

/// The text of the module at `path` and whether it is a file: a
/// built-in module's source is synthesized ([`builtin_source`]).
pub(super) fn module_text(path: &Path) -> Result<(String, bool), String> {
    match builtin_source(path) {
        Some(src) => Ok((src, false)),
        None => std::fs::read_to_string(path)
            .map(|src| (src, true))
            .map_err(|e| format!("import {}: {e}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_implemented_builtins_have_a_path() {
        assert_eq!(builtin_module_path("fs"), Some(PathBuf::from("node:fs")));
        assert_eq!(
            builtin_module_path("fs/promises"),
            Some(PathBuf::from("node:fs/promises"))
        );
        assert_eq!(builtin_module_path("path"), None);
    }

    #[test]
    fn a_wrapper_forwards_its_parameters_in_order() {
        let src = builtin_source(Path::new("node:fs")).unwrap();
        assert!(src.contains(
            "export function writeFileSync(path: string, data: string): void \
             { __torajs_fs.writeFileSync(path, data); }"
        ));
        assert!(src.contains(
            "export function existsSync(path: string): boolean \
             { return __torajs_fs.existsSync(path); }"
        ));
        assert_eq!(builtin_source(Path::new("/tmp/node:fs")), None);
    }

    /// The names of the top-level functions left once `src` links.
    fn linked_fns(tag: &str, src: &str) -> Vec<String> {
        use crate::ast::Stmt;
        let dir = std::env::temp_dir().join(format!("torajs-builtin-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("main.ts");
        std::fs::write(&entry, src).unwrap();
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        let out = super::super::resolve_imports(
            &mut ast,
            &dir,
            Some(&entry),
            super::super::DEFAULT_CONDITIONS,
        );
        std::fs::remove_dir_all(&dir).unwrap();
        out.unwrap();
        (ast.stmts.iter())
            .filter_map(|s| match s {
                Stmt::FnDecl { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_direct_call_leaves_no_wrapper_behind() {
        let src = "import { existsSync } from \"fs\";\nconsole.log(existsSync(\"/\"));\n";
        assert_eq!(linked_fns("direct", src), Vec::<String>::new());
        let src =
            "import { existsSync } from \"fs\";\nconst g = existsSync;\nconsole.log(g(\"/\"));\n";
        assert_eq!(linked_fns("value", src), vec!["existsSync".to_string()]);
    }

    #[test]
    fn a_member_call_through_the_module_object_leaves_nothing_behind() {
        for (tag, src) in [
            (
                "star",
                "import * as fs from \"fs\";\nconsole.log(fs.existsSync(\"/\"));\n",
            ),
            (
                "alias",
                "import * as m from \"fs\";\nconsole.log(m.existsSync(\"/\"));\n",
            ),
            (
                "dflt",
                "import fs from \"fs\";\nconsole.log(fs.existsSync(\"/\"));\n",
            ),
        ] {
            assert_eq!(linked_fns(tag, src), Vec::<String>::new(), "{tag}");
        }
    }

    #[test]
    fn a_rebinding_scope_keeps_its_own_call() {
        let src = "import { existsSync } from \"fs\";\n\
                   function f() { function existsSync(p: string) { return false; } \
                   return existsSync(\"/\"); }\nconsole.log(f(), existsSync(\"/\"));\n";
        assert_eq!(linked_fns("nested", src), vec!["f".to_string()]);
        let src = "import fs from \"fs\";\nfs.existsSync = (p: string) => false;\n\
                   console.log(fs.existsSync(\"/\"));\n";
        // the object keeps every wrapper, under whatever name it landed
        let kept = linked_fns("written", src);
        assert!(kept.iter().any(|n| n.ends_with("existsSync")), "{kept:?}");
        let src = "import fs from \"fs\";\nfs.existsSync &&= (p: string) => false;\n\
                   console.log(fs.existsSync(\"/\"));\n";
        let kept = linked_fns("logical", src);
        assert!(kept.iter().any(|n| n.ends_with("existsSync")), "{kept:?}");
    }

    #[test]
    fn only_the_module_s_own_functions_and_objects_are_rewritten() {
        // a function the program wrote in a wrapper's shape is its own
        let src = "import { existsSync } from \"fs\";\n\
                   function probe(p: string) { return __torajs_fs.existsSync(p); }\n\
                   console.log(probe(\"/\"), existsSync(\"/\"));\n";
        assert_eq!(linked_fns("shape", src), vec!["probe".to_string()]);
        // an object the program built may read a binding in its
        // temporal dead zone, so it stays, and with it the wrapper
        let src = "import { existsSync } from \"fs\";\n\
                   const o = { existsSync, later };\nconst later = 1;\n";
        assert_eq!(linked_fns("own", src), vec!["existsSync".to_string()]);
        // a direct eval may read any binding by name, `fs.promises` and
        // the functions of `fs/promises` among them
        let src = "import fs from \"fs\";\neval(\"fs\");\n";
        assert_eq!(linked_fns("eval", src).len(), 14);
    }

    #[test]
    fn fs_holds_the_promises_module_s_own_object() {
        let src = builtin_source(Path::new("node:fs")).unwrap();
        assert!(src.starts_with("import promises from \"fs/promises\";\nexport { promises };\n"));
        assert!(src.ends_with("readdirSync: readdirSync, promises: promises };\n"));
        // the default export holding it still lowers every other
        // member call, and nothing of either module is left
        let src = "import fs from \"fs\";\nconsole.log(fs.existsSync(\"/\"));\n";
        assert_eq!(linked_fns("sealed", src), Vec::<String>::new());
        // a read of `fs.promises` keeps the default export and so every
        // function of both modules; so does the binding a named import
        // of `promises` links to, which reads the object as a value
        let src =
            "import fs from \"fs\";\nconst p = fs.promises;\nconsole.log(fs.existsSync(\"/\"));\n";
        assert_eq!(linked_fns("member", src).len(), 14);
        let src = "import { promises } from \"fs\";\nconsole.log(promises.exists(\"/\"));\n";
        assert_eq!(linked_fns("named", src).len(), 7);
    }
}
