//! §13.3.12 ImportMeta: each module's `import.meta` is one ordinary
//! object, made the first time the module evaluates `import.meta` and
//! the same object at every later evaluation. The parser reads
//! `import.meta` as a call of [`IMPORT_META`]; [`bind`] renames those
//! calls in one module to an accessor of that module's own and defines
//! the accessor beside the module's statements. Only a module that
//! spells `import.meta` gets one.
//!
//! HostGetImportMetaProperties gives the object the properties bun
//! gives it: `url`, `main` (whether the module is the program's
//! entry), `dir` / `dirname`, `file`, and `filename` / `path`. Each is
//! an own data property of an object whose [[Prototype]] is null, as
//! for any object HostFinalizeImportMeta leaves alone. `url` is the
//! path's `file:` URL, which the runtime encodes.
//!
//! The path is the module's file as the compiler reads it, unless the
//! build is an executable that outlives its sources
//! ([`with_paths_beside_executable`]): there the entry's directory is
//! taken to be the directory the running executable sits in, and each
//! module keeps its place relative to the entry. Only that relative
//! place is written into the executable; the path is made at run time,
//! the first time the module evaluates `import.meta`.

use std::cell::Cell;
use std::ops::Range;
use std::path::{Path, PathBuf};

use super::symbol;
use crate::ast::{Ast, Expr, Stmt};

thread_local! {
    /// Whether the build resolving now on this thread places its
    /// modules beside the executable.
    static BESIDE_EXECUTABLE: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f`, a build's resolution of its imports, with each module's
/// `import.meta` paths placed beside the running executable when
/// `beside` holds, and naming the module's source file otherwise.
pub fn with_paths_beside_executable<R>(beside: bool, f: impl FnOnce() -> R) -> R {
    // cleared however `f` leaves
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            BESIDE_EXECUTABLE.with(|c| c.set(false));
        }
    }
    BESIDE_EXECUTABLE.with(|c| c.set(beside));
    let _clear = Clear;
    f()
}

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
/// arena; a program read from stdin is the module [`symbol::STDIN`].
/// Each walk's keys start with the entry's ([`entry_keys`]).
pub(super) fn bind_entry(
    ast: &mut Ast,
    base_dir: &Path,
    entry: Option<&Path>,
) -> Result<(), String> {
    let module = || entry_module(base_dir, entry);
    let mut stmts = std::mem::take(&mut ast.stmts);
    let mut first = symbol::Keys::default();
    let bound = bind(
        ast,
        0..ast.exprs.len(),
        &mut stmts,
        module,
        &mut first,
        true,
    );
    ast.stmts = stmts;
    bound
}

/// The accessor keys a walk starts from: the entry's taken first when
/// the program spells `import.meta` ([`bind_entry`] already bound it).
/// Two modules on one key would declare two accessors of one name in
/// the flattened program, the later silently replacing the earlier, so
/// [`bind`] refuses the second; one module loaded again (another
/// request shape, another walk) keeps its key.
pub(super) fn entry_keys(
    ast: &Ast,
    base_dir: &Path,
    entry: Option<&Path>,
) -> Result<symbol::Keys, String> {
    let mut keys = symbol::Keys::default();
    if ast.import_meta_present {
        let (_, identity) = entry_module(base_dir, entry)?;
        keys.claim(&identity)?;
    }
    Ok(keys)
}

/// The entry's path and identity. A program read from stdin has no
/// file: its identity is [`symbol::STDIN`].
fn entry_module(base_dir: &Path, entry: Option<&Path>) -> Result<(PathBuf, String), String> {
    match entry {
        Some(p) => {
            let p = p.canonicalize().unwrap_or(p.into());
            let id = identity(&p, base_dir)?;
            Ok((p, id))
        }
        None => Ok((base_dir.join(symbol::STDIN), symbol::STDIN.to_string())),
    }
}

/// The identity of the module at `module`, as [`symbol`] spells it: a
/// built-in module's [`symbol::builtin_identity`], a file's
/// [`symbol::file_identity`] against the project directory
/// `base_dir`. It does not depend on where the project sits on disk,
/// so neither does any name keyed on it. `base_dir` is canonicalized
/// here since not every driver hands over a canonical one.
pub(super) fn identity(module: &Path, base_dir: &Path) -> Result<String, String> {
    let builtin = (module.to_str())
        .filter(|_| super::load_builtin::is_builtin(module))
        .and_then(|p| p.strip_prefix(super::load_builtin::SCHEME));
    if let Some(name) = builtin {
        return Ok(symbol::builtin_identity(name));
    }
    let base = base_dir
        .canonicalize()
        .unwrap_or_else(|_| base_dir.to_path_buf());
    symbol::file_identity(module, &base)
}

/// The accessor's name and the name of the binding that holds its
/// object, both from the module's key.
fn accessor_names(key: &symbol::ModuleKey) -> (String, String) {
    (key.ident(ACCESSOR), key.ident(OBJECT))
}

/// The roles of the accessor and of its object's binding.
const ACCESSOR: &str = "import_meta";
const OBJECT: &str = "import_meta_object";

/// Give the module whose path and identity `module()` answers, whose
/// expressions are `exprs` and whose statements are `stmts`, its own
/// `import.meta`, when it spells one; refused when another module in
/// `keys` already holds the module's key. `main` holds for the
/// program's entry.
pub(super) fn bind(
    ast: &mut Ast,
    exprs: Range<usize>,
    stmts: &mut Vec<Stmt>,
    module: impl FnOnce() -> Result<(PathBuf, String), String>,
    keys: &mut symbol::Keys,
    main: bool,
) -> Result<(), String> {
    if !ast.import_meta_present {
        return Ok(());
    }
    let sites: Vec<usize> = exprs
        .filter(|&i| matches!(&ast.exprs[i], Expr::Ident(n) if n == IMPORT_META))
        .collect();
    if sites.is_empty() {
        return Ok(());
    }
    // one name per module file: every walk of the module reaches the
    // same accessor
    let (module, identity) = module()?;
    let key = keys
        .claim(&identity)
        .map_err(|e| format!("import.meta: {e}"))?;
    let (name, object) = accessor_names(&key);
    for i in sites {
        ast.exprs[i] = Expr::Ident(name.clone());
    }
    let paths = if BESIDE_EXECUTABLE.with(Cell::get) {
        Paths::BesideExecutable(beside_entry(&identity)?)
    } else {
        Paths::Source(&module)
    };
    let src = accessor_source(&name, &object, &module, paths, main);
    let decls = crate::parser::entry::synth::parse_synth_source(ast, &src)
        .expect("import.meta accessor parse");
    stmts.splice(0..0, decls);
    Ok(())
}

/// Where a module's `import.meta` paths come from.
enum Paths<'a> {
    /// The module's source file, written into the program.
    Source(&'a Path),
    /// The module's place relative to the entry's directory
    /// ([`beside_entry`]), read beside the executable at run time.
    BesideExecutable((usize, String)),
}

/// The place of the module whose identity is `identity` relative to
/// the entry's directory: how many directories up from it, then the
/// path down. An identity that is not relative to the entry's
/// directory has no such place.
fn beside_entry(identity: &str) -> Result<(usize, String), String> {
    if identity == symbol::STDIN {
        return Ok((0, identity.to_string()));
    }
    if let Some(rel) = identity.strip_prefix("./") {
        return Ok((0, rel.to_string()));
    }
    let mut rel = identity;
    let mut up = 0;
    while let Some(rest) = rel.strip_prefix("../") {
        rel = rest;
        up += 1;
    }
    if up == 0 {
        return Err(format!(
            "import.meta: `{identity}` has no place relative to the entry's directory"
        ));
    }
    Ok((up, rel.to_string()))
}

/// The accessor and the binding that holds its object once made. A
/// `var` and a function declaration both hoist, so a call that reaches
/// the module before its body runs (through an import cycle) still
/// finds the accessor and makes the object then.
fn accessor_source(name: &str, object: &str, module: &Path, paths: Paths, main: bool) -> String {
    let file = module.file_name().map(|f| f.to_string_lossy());
    let file = js_string(file.as_deref().unwrap_or(""));
    let url_of = crate::ssa_lower_call_class_synth::import_meta::URL;
    let (made, path, dir) = match paths {
        Paths::Source(module) => {
            let dir = module.parent().map(|d| d.to_string_lossy());
            let dir = js_string(dir.as_deref().unwrap_or(""));
            (String::new(), js_string(&module.to_string_lossy()), dir)
        }
        // both made by the kernel: a String method here would follow a
        // user's patch of `String.prototype`, and a program that spells
        // `setPrototypeOf` stands every such call down to the any lane
        Paths::BesideExecutable((up, rel)) => {
            use crate::ssa_lower_call_class_synth::import_meta::{DIR, PATH};
            let rel = js_string(&rel);
            let made = format!(
                "const p: string = {PATH}({up}, {rel});\n\
                 const d: string = {DIR}({up}, {rel});\n"
            );
            (made, "p".to_string(), "d".to_string())
        }
    };
    format!(
        "var {object}: any;\n\
         function {name}(): any {{\n\
         if ({object} === undefined) {{\n\
         {made}\
         {object} = {{ __proto__: null, url: {url_of}({path}), main: {main}, dir: {dir}, \
         dirname: {dir}, file: {file}, filename: {path}, path: {path} }};\n\
         }}\n\
         return {object};\n\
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

    const BASE: &str = "/nonexistent-torajs-proj/app";

    /// The name the shared symbol function gives the accessor of
    /// `identity`.
    fn shared_name(identity: &str) -> String {
        symbol::ModuleKey::of(identity).ident("import_meta")
    }

    /// An arena holding one `import.meta` site, bound by `run`; answers
    /// the name the site was renamed to.
    fn bound_name(run: impl FnOnce(&mut Ast) -> Result<(), String>) -> String {
        let mut ast = Ast {
            import_meta_present: true,
            ..Ast::default()
        };
        ast.exprs.push(Expr::Ident(IMPORT_META.to_string()));
        run(&mut ast).unwrap();
        match &ast.exprs[0] {
            Expr::Ident(n) => n.clone(),
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn the_accessor_is_named_by_the_shared_symbol_function() {
        let base = Path::new(BASE);
        let entry = base.join("main.ts");
        let got = bound_name(|ast| bind_entry(ast, base, Some(&entry)));
        let id = symbol::file_identity(&entry, base).unwrap();
        assert_eq!(got, shared_name(&id));
        assert_eq!(got, "__tmi$main$c27f06f4fc12880b$import_meta");

        let lib = base.join("lib/a.ts");
        let got = bound_name(|ast| {
            let mut stmts = Vec::new();
            let module = || Ok((lib.clone(), identity(&lib, base)?));
            bind(
                ast,
                0..1,
                &mut stmts,
                module,
                &mut Default::default(),
                false,
            )
        });
        let id = symbol::file_identity(&lib, base).unwrap();
        assert_eq!(got, shared_name(&id));
        assert_eq!(got, "__tmi$a$f7dd17e0979ce889$import_meta");

        let got = bound_name(|ast| bind_entry(ast, base, None));
        assert_eq!(got, shared_name(symbol::STDIN));
        assert_eq!(got, "__tmi$_stdin_$a93690c2c8ea1c56$import_meta");
    }

    #[test]
    fn the_name_does_not_depend_on_where_the_project_sits() {
        let a = identity(Path::new("/a/proj/lib/a.ts"), Path::new("/a/proj")).unwrap();
        let b = identity(
            Path::new("/b/deeper/other/lib/a.ts"),
            Path::new("/b/deeper/other"),
        )
        .unwrap();
        assert_eq!(a, b);
        assert_eq!(
            accessor_names(&symbol::ModuleKey::of(&a)),
            accessor_names(&symbol::ModuleKey::of(&b))
        );
    }

    #[test]
    fn an_identity_is_the_shared_one() {
        let base = Path::new(BASE);
        let id = |m: &str| identity(Path::new(m), base).unwrap();
        assert_eq!(id("/nonexistent-torajs-proj/app/main.ts"), "./main.ts");
        assert_eq!(id("/nonexistent-torajs-proj/app/lib/a.ts"), "./lib/a.ts");
        assert_eq!(id("/nonexistent-torajs-proj/shared/x.ts"), "../shared/x.ts");
        assert_eq!(id("node:fs"), symbol::builtin_identity("fs"));
        assert_eq!(entry_module(base, None).unwrap().1, symbol::STDIN);
        assert_eq!(
            accessor_names(&symbol::ModuleKey::of("./main.ts")),
            (
                "__tmi$main$c27f06f4fc12880b$import_meta".to_string(),
                "__tmi$main$c27f06f4fc12880b$import_meta_object".to_string()
            )
        );
    }

    #[test]
    fn a_walk_s_keys_admit_the_entry_again() {
        let mut ast = Ast::default();
        let base = Path::new(BASE);
        let entry = base.join("main.ts");
        assert_eq!(
            entry_keys(&ast, base, Some(&entry))
                .unwrap()
                .claim("./b.ts"),
            Ok(symbol::ModuleKey::of("./b.ts"))
        );
        ast.import_meta_present = true;
        let mut keys = entry_keys(&ast, base, Some(&entry)).unwrap();
        assert!(keys.claim("./main.ts").is_ok());
        assert!(keys.claim("./lib/a.ts").is_ok());
    }

    #[test]
    fn a_taken_key_refuses_a_second_module_at_bind() {
        let base = Path::new(BASE);
        let mut keys = symbol::Keys::default();
        let mut run = |path: &str, identity: &str| {
            let mut ast = Ast {
                import_meta_present: true,
                ..Ast::default()
            };
            ast.exprs.push(Expr::Ident(IMPORT_META.to_string()));
            let module = || Ok((base.join(path), identity.to_string()));
            bind(&mut ast, 0..1, &mut Vec::new(), module, &mut keys, false)
        };
        assert_eq!(run("a.ts", "./a.ts"), Ok(()));
        assert_eq!(run("a.ts", "./a.ts"), Ok(()));
        assert_eq!(run("b.ts", "./b.ts"), Ok(()));
    }

    #[test]
    fn a_place_beside_the_entry_is_read_off_the_identity() {
        let place = beside_entry;
        assert_eq!(place("./a"), Ok((0, "a".to_string())));
        assert_eq!(place("./lib/a.ts"), Ok((0, "lib/a.ts".to_string())));
        assert_eq!(place("../shared/x.ts"), Ok((1, "shared/x.ts".to_string())));
        assert_eq!(place("../../a"), Ok((2, "a".to_string())));
        assert_eq!(place(symbol::STDIN), Ok((0, symbol::STDIN.to_string())));
        assert!(place("/abs/a.ts").is_err());
        assert!(place("C:\\a.ts").is_err());
    }

    /// The source of the accessor bound for the module at `lib` under
    /// `base`, with paths beside the executable when `beside` holds.
    fn bound_source(beside: bool, lib: &Path, base: &Path) -> String {
        let mut ast = Ast {
            import_meta_present: true,
            ..Ast::default()
        };
        ast.exprs.push(Expr::Ident(IMPORT_META.to_string()));
        let module = || Ok((lib.to_path_buf(), identity(lib, base)?));
        let mut keys = Default::default();
        let id = identity(lib, base).unwrap();
        let (name, object) = accessor_names(&symbol::ModuleKey::of(&id));
        with_paths_beside_executable(beside, || {
            bind(&mut ast, 0..1, &mut Vec::new(), module, &mut keys, false)
        })
        .unwrap();
        let paths = if beside {
            Paths::BesideExecutable(beside_entry(&id).unwrap())
        } else {
            Paths::Source(lib)
        };
        accessor_source(&name, &object, lib, paths, false)
    }

    #[test]
    fn beside_the_executable_only_the_place_is_written() {
        let base = Path::new(BASE);
        let lib = Path::new("/nonexistent-torajs-proj/shared/x.ts");
        let src = bound_source(true, lib, base);
        assert!(src.contains("__torajs_import_meta_path(1, \"shared/x.ts\")"));
        assert!(src.contains("__torajs_import_meta_dir(1, \"shared/x.ts\")"));
        assert!(
            !src.contains(".slice(") && !src.contains(".lastIndexOf("),
            "{src}"
        );
        assert!(src.contains("file: \"x.ts\""));
        assert!(!src.contains("nonexistent-torajs-proj"), "{src}");
        let src = bound_source(false, lib, base);
        assert!(src.contains("filename: \"/nonexistent-torajs-proj/shared/x.ts\""));
        assert!(!src.contains("__torajs_import_meta_path"));
        // the switch does not outlive the resolution it was given to
        assert!(!BESIDE_EXECUTABLE.with(Cell::get));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_project_directory_gives_the_real_one_s_identity() {
        let dir = std::env::temp_dir().join(format!("torajs-import-meta-{}", std::process::id()));
        let real = dir.join("real");
        std::fs::create_dir_all(real.join("lib")).unwrap();
        std::fs::write(real.join("lib/a.ts"), "").unwrap();
        let link = dir.join("link");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let module = real.join("lib/a.ts").canonicalize().unwrap();
        let got = identity(&module, &link).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(got, "./lib/a.ts");
    }
}
