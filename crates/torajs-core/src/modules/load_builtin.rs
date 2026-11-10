//! A built-in module as a module record the resolver loads like any
//! other. `path`, `events`, `os`, `stream`, `stream/promises`,
//! `child_process`, `http`, `assert`, `assert/strict`, `util`,
//! `util/types`, `test` and `url` are written in full as TypeScript, as
//! are the `internal/` modules they share, which only another built-in
//! module can import. For `fs`, `fs/promises` and `process` the source
//! is synthesized here, one `export function` per function export whose
//! body forwards to the runtime namespace, one `export const` per value
//! export that reads the namespace's member, plus the default export:
//! an object of the functions, or the namespace itself. The importer
//! then binds, re-exports and passes these functions around as ordinary
//! values; a direct call still lowers straight to the runtime helper,
//! and a read of a value export or of the namespace reads the namespace
//! in place (`ast::lower_builtin_wrapper_calls`). `fs` also exports
//! `promises`, the default export of `fs/promises` itself, so
//! `fs.promises` and that module's object are one object.
//!
//! The namespace a body reads is spelled with the reserved `__torajs_`
//! prefix: a program's own `fs` binding (an `import * as fs from "fs"`
//! among them) must not capture it.

use std::path::{Path, PathBuf};

mod node_assert;
mod node_assert_api;
mod node_assert_throws;
mod node_child_process;
mod node_events;
mod node_http;
mod node_http_client;
mod node_http_outgoing;
mod node_http_server;
mod node_internal_buffer;
mod node_os;
mod node_path;
mod node_stream;
mod node_stream_chunk;
mod node_stream_readable;
mod node_stream_transform;
mod node_stream_util;
mod node_stream_writable;
mod node_test;
mod node_test_context;
mod node_test_mock;
mod node_test_report;
mod node_test_run;
mod node_url;
mod node_url_legacy;
mod node_util;
mod node_util_comparisons;
mod node_util_errors;
mod node_util_fn_kind;
mod node_util_inspect;
mod node_util_inspect_format;
mod node_util_inspect_kind;
mod node_util_inspect_layout;
mod node_util_inspect_raw;
mod node_util_parse_args;
mod node_util_types;

/// The reserved spellings of the `fs` / `fs/promises` / `process`
/// runtime namespaces, which the source of a built-in module reads
/// (`builtin_source`): a program binding named `fs` or `process` never
/// shadows them.
pub(crate) const RESERVED_FS: &str = "__torajs_fs";
pub(crate) const RESERVED_FS_PROMISES: &str = "__torajs_fs_promises";
pub(crate) const RESERVED_PROCESS: &str = "__torajs_process";
/// The injected `process` object's end, which the lowering calls where
/// the program leaves (`inject_process`'s `ext` part declares it).
pub(crate) const PROCESS_END: &str = "__torajs_process_end";
/// Its `beforeExit` emit, which the lowering calls once the job queue
/// is empty.
pub(crate) const PROCESS_BEFORE_EXIT: &str = "__torajs_process_before_exit";

/// The namespace ident `name` reads: a reserved spelling answers its
/// program-visible one. The `os`, `child_process` and `http` modules'
/// kernels answer their module's name, so a target without a host
/// names that module.
pub(crate) fn namespace_spelling(name: &str) -> &str {
    use crate::ssa_lower_call_class_synth::{child_process, net, os};
    match name {
        RESERVED_FS => "fs",
        RESERVED_FS_PROMISES => "fs_promises",
        RESERVED_PROCESS => "process",
        os::TEXT | os::NUMBER => "os",
        child_process::RUN | child_process::UTF8 => "child_process",
        n if net::is_kernel(n) => "http",
        other => other,
    }
}

/// The runtime namespace a reserved spelling reads. Only the reserved
/// spellings reach one: in a module `fs` is no global binding, so a
/// program that never imports the module reads an unresolvable
/// reference there.
pub(crate) fn builtin_namespace(name: &str) -> Option<&'static str> {
    match name {
        RESERVED_FS => Some("fs"),
        RESERVED_FS_PROMISES => Some("fs_promises"),
        RESERVED_PROCESS => Some("process"),
        _ => None,
    }
}

/// The namespace object the ident `name` reads, if any. `fs` and
/// `fs_promises` are reached only through their reserved spellings.
pub(crate) fn ns_object_ident(name: &str) -> Option<&'static str> {
    let reserved = matches!(name, "fs" | "fs_promises");
    crate::globals_table::ns_object(name).filter(|_| !reserved)
}

/// Whether `name` is the reserved spelling of a runtime namespace.
pub(crate) fn is_reserved_namespace(name: &str) -> bool {
    matches!(name, RESERVED_FS | RESERVED_FS_PROMISES | RESERVED_PROCESS)
}

/// Whether the ident `name` reads the `process` namespace, under its
/// own name or its reserved spelling.
pub(crate) fn is_process(name: &str) -> bool {
    namespace_spelling(name) == "process"
}

/// The prefix of the virtual path a built-in module loads under; no
/// absolute file path starts with it.
const SCHEME: &str = "node:";

/// One function export: its name, its parameters with their types and
/// its return type. A parameter spelled with a trailing `?` is
/// optional.
type Export = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static str,
);

const PATH: (&str, &str) = ("path", "string");
const DATA: (&str, &str) = ("data", "string");

/// A module's data exports: their source and their names.
type Data = (&'static str, &'static [&'static str]);

const NO_DATA: Data = ("", &[]);

/// A built-in module's exports: the runtime namespace its source reads,
/// its function exports, its value exports (each the namespace's member
/// of that name), its re-exports (each a name and the built-in module
/// whose default export it is), its data exports, and whether its
/// default export is the namespace itself rather than an object of its
/// functions, re-exports and data.
struct Builtin {
    ns: &'static str,
    fns: &'static [Export],
    values: &'static [&'static str],
    reexports: &'static [(&'static str, &'static str)],
    data: Data,
    default_is_ns: bool,
}

const FS: Builtin = Builtin {
    ns: RESERVED_FS,
    fns: &[
        ("readFileSync", &[PATH], "string"),
        ("writeFileSync", &[PATH, DATA], "void"),
        ("appendFileSync", &[PATH, DATA], "void"),
        ("unlinkSync", &[PATH], "void"),
        ("mkdirSync", &[PATH], "void"),
        ("existsSync", &[PATH], "boolean"),
        ("readdirSync", &[PATH], "string[]"),
        ("accessSync", &[PATH, ("mode?", "number")], "void"),
    ],
    values: &[],
    reexports: &[("promises", "fs/promises")],
    // `fs.constants`: the `access` modes (`F_OK` alone asks only that
    // the path resolves)
    data: (
        "export const constants = { F_OK: 0, R_OK: 4, W_OK: 2, X_OK: 1 };\n",
        &["constants"],
    ),
    default_is_ns: false,
};

const FS_PROMISES: Builtin = Builtin {
    ns: RESERVED_FS_PROMISES,
    fns: &[
        ("readFile", &[PATH], "Promise<string>"),
        ("writeFile", &[PATH, DATA], "Promise<void>"),
        ("appendFile", &[PATH, DATA], "Promise<void>"),
        ("unlink", &[PATH], "Promise<void>"),
        ("mkdir", &[PATH], "Promise<void>"),
        ("exists", &[PATH], "Promise<boolean>"),
        ("readdir", &[PATH], "Promise<string[]>"),
        ("access", &[PATH, ("mode?", "number")], "Promise<void>"),
    ],
    values: &[],
    reexports: &[],
    data: NO_DATA,
    default_is_ns: false,
};

/// The members the global `process` has today; the module's default
/// export is that same object.
const PROCESS: Builtin = Builtin {
    ns: RESERVED_PROCESS,
    fns: &[
        ("cwd", &[], "string"),
        ("exit", &[("code", "number")], "void"),
    ],
    values: &["argv", "env", "platform", "stderr", "stdout"],
    reexports: &[],
    data: NO_DATA,
    default_is_ns: true,
};

fn table(name: &str) -> Option<&'static Builtin> {
    match name {
        "fs" => Some(&FS),
        "fs/promises" => Some(&FS_PROMISES),
        "process" => Some(&PROCESS),
        _ => None,
    }
}

/// A built-in module written in full as TypeScript source, as the
/// pieces it concatenates.
fn ts_source(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "path" => Some(&[node_path::SRC]),
        "events" => Some(&[node_events::SRC]),
        "os" => Some(&[node_os::SRC]),
        "stream" => Some(&[
            node_stream::SRC,
            node_stream_chunk::SRC,
            node_stream_readable::SRC,
            node_stream_writable::SRC,
            node_stream_transform::SRC,
            node_stream_util::SRC,
        ]),
        "stream/promises" => Some(&[node_stream_util::PROMISES_SRC]),
        "child_process" => Some(&[node_child_process::SRC]),
        "http" => Some(&[
            node_http::SRC,
            node_http_outgoing::OUTGOING_SRC,
            node_http_server::SRC,
            node_http_client::CLIENT_SRC,
        ]),
        "assert" => Some(&[
            node_assert::SRC,
            node_assert_api::SRC,
            node_assert_throws::SRC,
            node_assert_api::DEFAULT_SRC,
        ]),
        "assert/strict" => Some(&[node_assert_api::STRICT_SRC]),
        "internal/util/inspect" => Some(&[
            node_util_inspect::SRC,
            node_util_inspect_raw::SRC,
            node_util_inspect_kind::SRC,
            node_util_inspect_layout::SRC,
            node_util_errors::SRC,
            node_util_inspect_format::SRC,
        ]),
        "internal/util/comparisons" => Some(&[node_util_comparisons::SRC]),
        "internal/util/fn_kind" => Some(&[node_util_fn_kind::SRC]),
        "internal/buffer" => Some(&[node_internal_buffer::SRC]),
        "util" => Some(&[node_util::SRC, node_util_parse_args::SRC]),
        "util/types" => Some(&[node_util_types::SRC]),
        "test" => Some(&node_test_context::MODULE),
        "url" => Some(&[node_url::SRC, node_url_legacy::SRC, node_url::DEFAULT_SRC]),
        "internal/test_runner/reporter" => Some(&[node_test_report::REPORT_SRC]),
        "internal/test_runner/mock" => Some(&[node_test_mock::MOCK_SRC]),
        _ => None,
    }
}

/// The module `name` loads as: on a POSIX host `path/posix` is `path`
/// itself (`require("path/posix") === require("path")`).
fn canonical(name: &str) -> &str {
    if name == "path/posix" { "path" } else { name }
}

fn implemented(name: &str) -> bool {
    table(name).is_some() || ts_source(name).is_some()
}

/// The virtual path of the built-in module `name` (`fs`, without the
/// `node:` scheme), when tr implements it. An `internal/` module is not
/// one a program can name; only [`internal_module_path`] reaches it.
pub(super) fn builtin_module_path(name: &str) -> Option<PathBuf> {
    let name = canonical(name);
    (implemented(name) && !name.starts_with(INTERNAL))
        .then(|| PathBuf::from(format!("{SCHEME}{name}")))
}

/// The prefix of the modules only a built-in module may import: no
/// Node built-in starts with it, so a program's `node:internal/...`
/// is refused before it gets here.
const INTERNAL: &str = "internal/";

/// The virtual path of the `node:internal/` module `source` names, when
/// a built-in module (whose virtual path's directory, `importer_dir`, is
/// empty or itself under the scheme) imports one tr implements.
pub(super) fn internal_module_path(importer_dir: &Path, source: &str) -> Option<PathBuf> {
    let name = source.strip_prefix(SCHEME)?;
    let dir = importer_dir.to_str()?;
    let from_builtin = dir.is_empty() || dir.starts_with(SCHEME);
    (from_builtin && name.starts_with(INTERNAL) && ts_source(name).is_some())
        .then(|| PathBuf::from(source))
}

/// Whether `path` is a built-in module's virtual path.
pub(super) fn is_builtin(path: &Path) -> bool {
    (path.to_str())
        .and_then(|p| p.strip_prefix(SCHEME))
        .is_some_and(implemented)
}

/// The source of the module at `path`, when the path is a built-in
/// module's.
pub(super) fn builtin_source(path: &Path) -> Option<String> {
    let name = path.to_str()?.strip_prefix(SCHEME)?;
    if let Some(pieces) = ts_source(name) {
        return Some(super::test_patterns::with_patterns(name, pieces.concat()));
    }
    let module = table(name)?;
    let ns = module.ns;
    let mut src = String::new();
    for (name, module) in module.reexports {
        let local = reexport_local(module);
        src.push_str(&format!(
            "import {local} from \"{module}\";\nexport {{ {local} as {name} }};\n"
        ));
    }
    let (data, data_names) = module.data;
    src.push_str(data);
    for (name, params, ret) in module.fns {
        let typed: Vec<String> = params.iter().map(|(p, t)| format!("{p}: {t}")).collect();
        let args: Vec<&str> = params
            .iter()
            .map(|(p, _)| p.trim_end_matches('?'))
            .collect();
        let call = format!("{ns}.{name}({})", args.join(", "));
        let body = match *ret {
            "void" => format!("{call};"),
            _ => format!("return {call};"),
        };
        src.push_str(&format!(
            "export function {name}({}): {ret} {{ {body} }}\n",
            typed.join(", ")
        ));
    }
    for name in module.values {
        src.push_str(&format!("export const {name} = {ns}.{name};\n"));
    }
    if module.default_is_ns {
        src.push_str(&format!("export default {ns};\n"));
    } else {
        let fields: Vec<String> = (module.fns.iter().map(|(name, ..)| name))
            .map(|name| format!("{name}: {name}"))
            .chain(
                (module.reexports.iter())
                    .map(|(name, module)| format!("{name}: {}", reexport_local(module))),
            )
            .chain(data_names.iter().map(|name| format!("{name}: {name}")))
            .collect();
        src.push_str(&format!("export default {{ {} }};\n", fields.join(", ")));
    }
    Some(src)
}

/// The binding a built-in module imports another one's default export
/// under. Every module lands in one top level, and an import binding
/// keeps its spelling there, so the module's own name for it is
/// reserved: a program's free reference of the export's name
/// (`promises`) must stay unresolvable.
fn reexport_local(module: &str) -> String {
    format!("__builtin_{}", module.replace('/', "_"))
}

/// The text of the module at `path` and whether it is a file: a
/// built-in module's source comes from [`builtin_source`].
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
        assert_eq!(
            builtin_module_path("process"),
            Some(PathBuf::from("node:process"))
        );
        assert_eq!(
            builtin_module_path("path"),
            Some(PathBuf::from("node:path"))
        );
        assert_eq!(
            builtin_module_path("path/posix"),
            Some(PathBuf::from("node:path"))
        );
        assert_eq!(builtin_module_path("path/win32"), None);
        assert_eq!(
            builtin_module_path("events"),
            Some(PathBuf::from("node:events"))
        );
        assert_eq!(builtin_module_path("os"), Some(PathBuf::from("node:os")));
        assert_eq!(
            builtin_module_path("stream"),
            Some(PathBuf::from("node:stream"))
        );
        assert_eq!(
            builtin_module_path("stream/promises"),
            Some(PathBuf::from("node:stream/promises"))
        );
        assert_eq!(
            builtin_module_path("child_process"),
            Some(PathBuf::from("node:child_process"))
        );
        assert_eq!(
            builtin_module_path("assert"),
            Some(PathBuf::from("node:assert"))
        );
        assert_eq!(
            builtin_module_path("assert/strict"),
            Some(PathBuf::from("node:assert/strict"))
        );
        assert_eq!(
            builtin_module_path("util"),
            Some(PathBuf::from("node:util"))
        );
        assert_eq!(
            builtin_module_path("util/types"),
            Some(PathBuf::from("node:util/types"))
        );
        assert_eq!(
            builtin_module_path("test"),
            Some(PathBuf::from("node:test"))
        );
        assert_eq!(builtin_module_path("url"), Some(PathBuf::from("node:url")));
        assert_eq!(builtin_module_path("internal/util/inspect"), None);
        assert_eq!(builtin_module_path("internal/util/comparisons"), None);
        assert_eq!(builtin_module_path("internal/util/fn_kind"), None);
        assert_eq!(builtin_module_path("internal/buffer"), None);
        assert_eq!(builtin_module_path("internal/test_runner/reporter"), None);
    }

    #[test]
    fn only_a_built_in_module_reaches_an_internal_one() {
        let inspect = "node:internal/util/inspect";
        for dir in ["", "node:assert"] {
            assert_eq!(
                internal_module_path(Path::new(dir), inspect),
                Some(PathBuf::from(inspect)),
                "{dir}"
            );
        }
        assert_eq!(internal_module_path(Path::new("/tmp/app"), inspect), None);
        assert_eq!(
            internal_module_path(Path::new(""), "node:internal/nope"),
            None
        );
        assert_eq!(internal_module_path(Path::new(""), "node:assert"), None);
        let src = format!("import {{ inspect }} from \"{inspect}\";\nconsole.log(inspect);\n");
        assert!(resolved("internal", &src).is_err());
    }

    #[test]
    fn the_process_module_reads_the_namespace_it_defaults_to() {
        let src = builtin_source(Path::new("node:process")).unwrap();
        assert!(
            src.contains(
                "export function exit(code: number): void { __torajs_process.exit(code); }"
            )
        );
        assert!(src.contains("export function cwd(): string { return __torajs_process.cwd(); }"));
        assert!(src.contains("export const env = __torajs_process.env;"));
        assert!(src.ends_with("export default __torajs_process;\n"));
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
        linked(tag, src).0
    }

    /// The top-level functions and bindings left once `src` links, and
    /// how many expressions the program's statements still spell as the
    /// bare reserved `process` namespace.
    fn linked(tag: &str, src: &str) -> (Vec<String>, Vec<String>, usize) {
        use crate::ast::{Expr, Stmt};
        let ast = resolved(tag, src).unwrap();
        let named = |fns: bool| -> Vec<String> {
            (ast.stmts.iter())
                .filter_map(|s| match s {
                    Stmt::FnDecl { name, .. } if fns => Some(name.clone()),
                    Stmt::LetDecl { name, .. } if !fns => Some(name.clone()),
                    _ => None,
                })
                .collect()
        };
        let receivers: Vec<_> = (ast.exprs.iter())
            .filter_map(|e| match e {
                Expr::Member { obj, .. } => Some(*obj),
                _ => None,
            })
            .collect();
        let bare = (ast.exprs.iter().enumerate())
            .filter(|(i, e)| {
                matches!(e, Expr::Ident(n) if n == RESERVED_PROCESS)
                    && !receivers.contains(&crate::ast::ExprId(*i as u32))
            })
            .count();
        (named(true), named(false), bare)
    }

    /// `src` once its imports resolve.
    fn resolved(tag: &str, src: &str) -> Result<crate::ast::Ast, String> {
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
        out.map(|_| ast)
    }

    #[test]
    fn a_process_import_reads_the_namespace_in_place() {
        for (tag, src) in [
            (
                "pdflt",
                "import process from \"node:process\";\n\
                 console.log(process.platform, process.env.HOME);\n\
                 process.stdout.write(\"x\");\nprocess.exit(1);\n",
            ),
            (
                "pns",
                "import * as p from \"node:process\";\n\
                 console.log(p.platform, p.env.HOME, p.cwd());\n\
                 p.default.stdout.write(\"x\");\np.exit(1);\n",
            ),
            (
                "pnamed",
                "import { argv, env, exit, platform, stdout } from \"process\";\n\
                 console.log(argv.length, env.HOME, platform);\n\
                 stdout.write(\"x\");\nexit(1);\n",
            ),
        ] {
            let (fns, lets, bare) = linked(tag, src);
            assert_eq!(fns, Vec::<String>::new(), "{tag}");
            assert_eq!(lets, Vec::<String>::new(), "{tag}");
            assert_eq!(bare, 0, "{tag}");
        }
    }

    #[test]
    fn a_process_namespace_object_read_as_a_value_is_kept() {
        for (tag, read) in [
            ("ptypeof", "console.log(typeof p);"),
            ("pkeys", "console.log(Object.keys(p).length);"),
            ("parg", "function f(o: any) { return o; }\nf(p);"),
            ("pclosure", "const g = () => p;\ng();"),
        ] {
            let src = format!("import * as p from \"node:process\";\n{read}\n");
            let (_, lets, _) = linked(tag, &src);
            assert!(lets.contains(&"p".to_string()), "{tag}: {lets:?}");
        }
        // its member reads and calls are not reads of the object
        let src = "import * as p from \"process\";\n\
                   console.log(p.platform, p.argv.length, p.cwd(), p.default.platform);\n";
        let (_, lets, _) = linked("pmembers", src);
        assert_eq!(lets, Vec::<String>::new());
    }

    #[test]
    fn a_process_import_keeps_what_it_cannot_inline() {
        // a write through the namespace object keeps the object, and with
        // it the bindings its fields hold
        let (_, lets, _) = linked(
            "pwrite",
            "import * as p from \"node:process\";\np.platform = \"x\";\n",
        );
        assert!(lets.contains(&"p".to_string()), "{lets:?}");
        assert!(lets.contains(&"platform".to_string()), "{lets:?}");
        // a parameter of the same name is its own
        let (_, lets, bare) = linked(
            "pshadow",
            "import process from \"process\";\n\
             function f(process: number) { return process; }\n\
             console.log(f(1), process.argv.length);\n",
        );
        assert_eq!((lets, bare), (Vec::<String>::new(), 0));
    }

    #[test]
    fn a_destructured_name_moves_the_namespace_member_apart() {
        for (tag, src) in [
            (
                "pdns",
                "import * as ns from \"node:process\";\nconst { env } = ns;\nconsole.log(env);\n",
            ),
            (
                "pdglobal",
                "import * as ns from \"node:process\";\nconst [platform] = [1];\n\
                 const { env } = process;\nconsole.log(env, platform, ns);\n",
            ),
        ] {
            let ast = resolved(tag, src).unwrap();
            let env = (crate::ast::stmts_flat(&ast.stmts).into_iter())
                .filter(|s| matches!(s, crate::ast::Stmt::LetDecl { name, .. } if name == "env"))
                .count();
            assert_eq!(env, 1, "{tag}");
        }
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
        assert_eq!(linked_fns("eval", src).len(), 22);
    }

    #[test]
    fn fs_holds_the_promises_module_s_own_object() {
        let src = builtin_source(Path::new("node:fs")).unwrap();
        assert!(src.starts_with(
            "import __builtin_fs_promises from \"fs/promises\";\n\
             export { __builtin_fs_promises as promises };\n"
        ));
        assert!(src.ends_with(
            "accessSync: accessSync, promises: __builtin_fs_promises, constants: constants };\n"
        ));
        // the default export holding it still lowers every other
        // member call, and nothing of either module is left
        let src = "import fs from \"fs\";\nconsole.log(fs.existsSync(\"/\"));\n";
        assert_eq!(linked_fns("sealed", src), Vec::<String>::new());
        // a read of `fs.promises` as a value reads the promises module's
        // object, so that module's functions are kept (and the helpers
        // its `access` calls) but nothing of `fs`
        let src = "import fs from \"fs\";\nconst p = fs.promises;\n\
                   console.log(p, fs.existsSync(\"/\"));\n";
        assert_eq!(linked_fns("member", src).len(), 14);
        // a binding nothing reads only aliases it, and goes with it
        let src = "import fs from \"fs\";\nconst p = fs.promises;\n\
                   console.log(fs.existsSync(\"/\"));\n";
        assert_eq!(linked_fns("unread", src), Vec::<String>::new());
        let src = "import fs from \"fs\";\nconsole.log(fs.constants.R_OK);\n";
        assert_eq!(linked_fns("constants", src), Vec::<String>::new());
        // a named import of `promises` binds the object itself, and the
        // order the two modules load in decides nothing
        let src = "import { promises } from \"fs\";\nconsole.log(promises.exists(\"/\"));\n";
        assert_eq!(linked_fns("named", src), Vec::<String>::new());
        for (tag, src) in [
            (
                "pfirst",
                "import fsp from \"fs/promises\";\nimport fs from \"fs\";\n\
                 fs.existsSync(\"/\");\nfsp.exists(\"/\");\n",
            ),
            (
                "plast",
                "import fs from \"fs\";\nimport fsp from \"fs/promises\";\n\
                 fs.existsSync(\"/\");\nfsp.exists(\"/\");\n",
            ),
        ] {
            assert_eq!(linked_fns(tag, src), Vec::<String>::new(), "{tag}");
        }
    }

    #[test]
    fn a_url_import_by_name_leaves_the_classes_it_does_not_read() {
        let src = "import { fileURLToPath } from \"node:url\";\n\
                   console.log(fileURLToPath(\"file:///a\"));\n";
        let (fns, lets, _) = linked("urlpath", src);
        for gone in ["__url_URL", "__url_URLSearchParams", "__url"] {
            assert!(!lets.iter().any(|n| n == gone), "{gone}: {lets:?}");
        }
        assert!(fns.iter().any(|n| n == "fileURLToPath"), "{fns:?}");
        for gone in ["pathToFileURL", "__url_parse_into", "__url_format_object"] {
            assert!(!fns.iter().any(|n| n == gone), "{gone}: {fns:?}");
        }
        let ast = resolved("urlcls", src).unwrap();
        let classes: Vec<_> = (ast.stmts.iter())
            .filter_map(|s| match s {
                crate::ast::Stmt::ClassDecl { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert!(!classes.contains(&"Url"), "{classes:?}");
        // the class itself, imported, lands as the alias the injection
        // later drops
        let src = "import { URL } from \"url\";\nconsole.log(new URL(\"a:b\").href);\n";
        let (_, lets, _) = linked("urlclass", src);
        assert!(lets.iter().any(|n| n == "URL"), "{lets:?}");
        assert!(
            !lets.iter().any(|n| n == "__url_URLSearchParams"),
            "{lets:?}"
        );
    }

    #[test]
    fn a_self_hosted_call_reaches_its_helper_and_only_then_declares_it() {
        let src = "import { accessSync } from \"fs\";\naccessSync(\"/\");\n";
        let helpers = [
            "__torajs_fs_ts_error",
            "__torajs_fs_ts_arg_error",
            "__torajs_fs_ts_mode",
            "__torajs_fs_ts_nul_path",
            "__torajs_fs_ts_access_sync",
            "__torajs_fs_ts_access",
        ];
        assert_eq!(linked_fns("access", src), helpers);
        let src = "import fs from \"fs\";\nfs.promises.access(\"/\", fs.constants.R_OK);\n";
        let kept = linked_fns("paccess", src);
        assert!(
            helpers.iter().all(|h| kept.iter().any(|k| k == h)),
            "{kept:?}"
        );
    }
}
