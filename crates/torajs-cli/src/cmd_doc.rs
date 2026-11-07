//! `tr doc` — documentation from a module's export face. Each file is
//! parsed on its own, as the language server's hover does: the export
//! statements as written, before any desugar flattens classes or strips
//! `export`. A directory (the current one when no path is given) is
//! read as a package: each `exports` entry under the native profile's
//! conditions, else `main`, else `index.ts`.

mod extract;
mod infer;
mod members;
mod model;
mod render;
mod scan;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use torajs_core::parser::Dialect;
use torajs_resolve::json::Value;
use torajs_resolve::{PackageJson, Resolved, resolve_exports, resolve_file};
use torajs_target::Profile;

use render::FileDoc;

pub(crate) fn run(args: &[String]) -> ExitCode {
    let mut json = false;
    let mut inputs = Vec::new();
    for a in args {
        match a.as_str() {
            "--help" | "-h" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            "--json" => json = true,
            s if s.starts_with('-') => {
                eprintln!("error: unexpected argument `{s}`");
                return ExitCode::from(2);
            }
            s => inputs.push(s.to_string()),
        }
    }
    if inputs.is_empty() {
        inputs.push(".".to_string());
    }
    match document(&inputs) {
        Ok(files) => {
            let out = if json {
                render::json(&files)
            } else {
                render::text(&files)
            };
            print!("{out}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

fn print_help() {
    println!("tr doc — print the documentation of a module's exports");
    println!();
    println!("USAGE: tr doc [--json] [<file|dir>]...");
    println!();
    println!("  <dir>   a package: its package.json `exports` entries (native conditions),");
    println!("          else `main`, else index.ts; the current directory when none is given.");
    println!("          `exports` subpaths with a `*` pattern, and entries that are not scripts");
    println!("          (.ts .tsx .mts .cts .js .jsx .mjs .cjs .d.ts; `./package.json`, styles,");
    println!("          data files), are skipped");
    println!("  --json  one JSON document ({{\"version\":1,\"files\":[…]}}) instead of text");
    println!();
    println!("Types are printed as written; one left out prints as the checker infers it, or not");
    println!("at all where it cannot tell (a value read from an import, for one).");
}

fn document(inputs: &[String]) -> Result<Vec<FileDoc>, String> {
    let mut files = Vec::new();
    for input in inputs {
        let path = Path::new(input);
        if path.is_dir() {
            for (file, subpath) in package_entries(path)? {
                files.push(file_doc(&file, subpath)?);
            }
        } else {
            files.push(file_doc(path, None)?);
        }
    }
    Ok(files)
}

/// The entry files of the package in `dir`, each with the `exports`
/// subpath it answers.
fn package_entries(dir: &Path) -> Result<Vec<(PathBuf, Option<String>)>, String> {
    let manifest = dir.join("package.json");
    let pkg = match std::fs::read_to_string(&manifest) {
        Ok(text) => {
            Some(PackageJson::parse(&text).map_err(|e| format!("{}: {e}", manifest.display()))?)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", manifest.display())),
    };
    let in_dir = |rel: &str| -> Result<PathBuf, String> {
        let rel = rel.strip_prefix("./").unwrap_or(rel);
        let joined = if dir == Path::new(".") {
            PathBuf::from(rel)
        } else {
            dir.join(rel)
        };
        let s = joined.to_string_lossy().into_owned();
        resolve_file(&s, |p| Path::new(p).is_file())
            .map(PathBuf::from)
            .ok_or_else(|| format!("{s}: no such file"))
    };
    let Some(pkg) = pkg else {
        return Ok(vec![(in_dir("index.ts")?, None)]);
    };
    if let Some(exports) = pkg.exports() {
        let conditions = Profile::Native.conditions();
        let mut out = Vec::new();
        for subpath in export_subpaths(exports) {
            let resolved = resolve_exports(exports, &subpath, conditions)
                .map_err(|e| format!("{}: \"{subpath}\": {e}", manifest.display()))?;
            if let Resolved::Path(p) = resolved {
                let file = in_dir(&p)?;
                if script_dialect(&file).is_some() {
                    out.push((file, Some(subpath)));
                }
            }
        }
        return Ok(out);
    }
    let main = pkg.main().unwrap_or("index.ts");
    Ok(vec![(in_dir(main)?, None)])
}

/// The subpaths an `exports` value names: `.` for the sugar forms,
/// else each `.`-key without a `*` pattern.
fn export_subpaths(exports: &Value) -> Vec<String> {
    let Some(map) = exports.as_object() else {
        return vec![".".to_string()];
    };
    let keys: Vec<String> = map
        .keys()
        .map(|k| k.to_string_lossy().into_owned())
        .collect();
    if !keys.iter().any(|k| k.starts_with('.')) {
        return vec![".".to_string()];
    }
    keys.into_iter().filter(|k| !k.contains('*')).collect()
}

/// The grammar a script file is read under, by its extension; `None`
/// for a file that is not a script, which an `exports` entry may also
/// name (`"./package.json": "./package.json"`).
fn script_dialect(path: &Path) -> Option<Dialect> {
    let name = path.file_name()?.to_str()?;
    if [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|s| name.ends_with(s))
    {
        return Some(Dialect::Dts);
    }
    match path.extension()?.to_str()? {
        "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some(Dialect::of_path(path)),
        _ => None,
    }
}

fn file_doc(path: &Path, subpath: Option<String>) -> Result<FileDoc, String> {
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
    let dialect = script_dialect(path).unwrap_or_else(|| Dialect::of_path(path));
    let tokens = torajs_core::lexer::tokenize_as(&text, false, dialect)
        .map_err(|e| format!("{shown}: {e}"))?;
    let (mut ast, tables) = torajs_core::parser::parse_program_doc(&text, &tokens, false, dialect)
        .map_err(|e| format!("{shown}: {e}"))?;
    ast.source = text.clone();
    ast.warm_newline_cache();
    let src = scan::Src::new(&text, &tokens, &ast.type_ann_spans);
    let inf = infer::Inference::new(&ast);
    let nodes = extract::file_nodes(&inf, &tables, &src);
    Ok(FileDoc {
        path: shown,
        subpath,
        nodes,
    })
}
