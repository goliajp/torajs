//! A library's own import bindings against the names already taken.
//!
//! A nested `import { f as helper } from "./dep"` binds `helper` in the
//! library's module scope only, but the resolver lands `dep`'s `f` at
//! the program's flat top level under that spelling. When the entry, an
//! earlier injection or another library's binding of another module
//! already holds `helper`, the two collapse into
//! one global — an entry `const helper = "mine"` stored over a function
//! symbol. The census never sees it: the spelling is the importer's
//! request, which it treats as landing visible on purpose.
//!
//! The binding belongs to the library, so the library is where it
//! moves: the clause's local spelling becomes `__m<k>_<name>` and every
//! reference in the library's arena slice follows, before the clause
//! queues its request. The dependency then lands under the mangle the
//! ordinary single-alias way.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Stmt};
use crate::modules::resolve_state::ResolveState;

use super::class_rename::rename_in_anns;
use super::refs::{read_names, rebinds_elsewhere, rewrite_lib_ref_sites, rewrite_lib_refs};
use super::seed::SeedNames;

mod ambiguous;

use ambiguous::ambiguous_ann;

/// Mangle each import binding of the lib whose spelling another
/// binding already holds. The lib's entry in
/// `st.import_mangles_by_path` keeps the spelling stable across the
/// lib's re-parses (one request per visit), so a repeat clause asks
/// for the landing the first one made. `st.landed_by_path` answers,
/// per dependency path, the spelling each of its decls landed under —
/// an import of the very decl that holds the spelling is that binding.
pub(in crate::modules) fn mangle_colliding_import_bindings(
    ast: &mut Ast,
    lib_section: &mut [Stmt],
    lib_expr_offset: usize,
    target_dir: &Path,
    target_path: &Path,
    conditions: &[&str],
    st: &mut ResolveState,
) -> Result<(), String> {
    let ResolveState {
        seen_names: seed,
        landed_by_path: landed,
        import_mangles_by_path,
        mangle_seq,
        ..
    } = st;
    let mut moves = Moves {
        memory: (import_mangles_by_path.entry(target_path.to_path_buf())).or_default(),
        seq: mangle_seq,
        blind: HashMap::new(),
        sites: HashMap::new(),
    };
    let mut scan = Scan {
        dir: target_dir,
        conditions,
        offset: lib_expr_offset,
        values: None,
    };
    for i in 0..lib_section.len() {
        let Some(clause) = classify(ast, &lib_section[i], &mut scan, seed, moves.memory) else {
            continue;
        };
        for cand in &clause.candidates {
            if must_move(lib_section, &clause, landed, seed, moves.memory, cand) {
                let lib = Lib {
                    ast: &mut *ast,
                    section: &mut *lib_section,
                    expr_offset: lib_expr_offset,
                };
                mangle_one(lib, i, &clause.source, &cand.1, &mut moves)?;
            }
        }
    }
    if !moves.blind.is_empty() {
        rewrite_lib_refs(ast, lib_expr_offset, &moves.blind);
    }
    if !moves.sites.is_empty() {
        rewrite_lib_ref_sites(ast, lib_section, lib_expr_offset, &moves.sites);
    }
    Ok(())
}

/// The lib's mangle per spelling (kept across its re-parses), the
/// program-wide mangle counter, and the renames the lib's references
/// follow: `blind` over the whole arena slice, `sites` only where no
/// enclosing frame binds the name.
struct Moves<'a> {
    memory: &'a mut HashMap<String, String>,
    seq: &'a mut usize,
    blind: HashMap<String, String>,
    sites: HashMap<String, String>,
}

struct Lib<'a> {
    ast: &'a mut Ast,
    section: &'a mut [Stmt],
    expr_offset: usize,
}

/// Where the lib's import sources resolve from, and the names the
/// lib reads as values, collected on first use.
struct Scan<'a> {
    dir: &'a Path,
    conditions: &'a [&'a str],
    offset: usize,
    values: Option<HashSet<String>>,
}

/// One import clause of the lib and the bindings of it whose spelling
/// is taken: (imported name, local binding, whether an earlier library
/// binds the spelling as a value of another module).
struct Clause {
    source: String,
    path: Option<PathBuf>,
    candidates: Vec<(Option<String>, String, bool)>,
}

/// Split the clause's bindings into those whose spelling is taken and
/// the rest; the rest the lib reads as values are recorded against
/// their module.
fn classify(
    ast: &Ast,
    stmt: &Stmt,
    scan: &mut Scan,
    seed: &mut SeedNames,
    memory: &HashMap<String, String>,
) -> Option<Clause> {
    let Stmt::ImportDecl {
        source,
        named,
        default,
        namespace,
        type_only: false,
        ..
    } = stmt
    else {
        return None;
    };
    if crate::modules::is_builtin_module_source(source) {
        return None;
    }
    let mut bindings: Vec<(Option<&str>, &str)> = Vec::new();
    for (orig, alias) in named {
        bindings.push((Some(orig.as_str()), alias.as_deref().unwrap_or(orig)));
    }
    bindings.extend(default.iter().map(|d| (None, d.as_str())));
    bindings.extend(namespace.iter().map(|n| (None, n.as_str())));
    if bindings.is_empty() {
        return None;
    }
    let path = crate::modules::resolve_path(scan.dir, source, scan.conditions).ok();
    let offset = scan.offset;
    let values = (scan.values).get_or_insert_with(|| read_names(ast, offset));
    let read = |b: &str| values.contains(b) && namespace.as_deref() != Some(b);
    let lib_apart = |b: &str| read(b) && seed.lib_apart(b, path.as_deref());
    let (candidates, fresh): (Vec<_>, Vec<_>) = (bindings.into_iter())
        .map(|(o, b)| (o.map(str::to_string), b.to_string()))
        .partition(|(_, b)| {
            memory.contains_key(b)
                || seed.hard.contains(b)
                || seed.reserved.contains_key(b)
                || lib_apart(b)
        });
    let candidates: Vec<_> = (candidates.into_iter())
        .map(|(o, b)| {
            let apart = lib_apart(&b);
            (o, b, apart)
        })
        .collect();
    let fresh = fresh.into_iter().map(|(_, b)| b).filter(|b| read(b));
    seed.bind_lib_values(fresh, path.as_deref());
    Some(Clause {
        source: source.clone(),
        path,
        candidates,
    })
}

/// Whether a taken binding has to leave its spelling: another binding
/// holds it, and it is not the landing of the very decl it imports.
fn must_move(
    lib_section: &[Stmt],
    clause: &Clause,
    landed: &HashMap<PathBuf, HashMap<String, String>>,
    seed: &SeedNames,
    memory: &HashMap<String, String>,
    (orig, b, lib_apart): &(Option<String>, String, bool),
) -> bool {
    let path = clause.path.as_deref();
    let same_landing = orig.as_deref().is_some_and(|o| {
        path.and_then(|p| landed.get(p))
            .and_then(|l| l.get(o))
            .is_some_and(|l| l == b)
    });
    let held = memory.contains_key(b) || seed.hard.contains(b);
    let reserved_elsewhere = seed
        .reserved
        .get(b)
        .is_some_and(|p| Some(p.as_path()) != path);
    // the entry's import of the spelling may resolve to this very
    // binding through the library's own `export { b }` (reached by
    // an `export *` chain), so a reservation alone does not set them
    // apart there
    let reserved_apart = reserved_elsewhere && !reexports_as_itself(lib_section, b);
    (held || reserved_apart || *lib_apart) && !same_landing
}

/// Move binding `b` of the lib's statement `i` to its mangle and queue
/// the reference rewrite the lib's rebinding of the spelling calls for.
fn mangle_one(lib: Lib, i: usize, source: &str, b: &str, moves: &mut Moves) -> Result<(), String> {
    let Lib {
        ast,
        section: lib_section,
        expr_offset: lib_expr_offset,
    } = lib;
    if let Some(ann) = ambiguous_ann(ast, lib_section, lib_expr_offset, b) {
        return Err(format!(
            "import {source}: the binding '{b}' must be renamed apart from the \
             program's top-level '{b}', but the annotation '{ann}' could name \
             either it or a type parameter spelled '{b}'"
        ));
    }
    let seq = &mut *moves.seq;
    let mangled = (moves.memory.entry(b.to_string()))
        .or_insert_with(|| {
            *seq += 1;
            format!("__m{}_{b}", *seq)
        })
        .clone();
    rename_binding(&mut lib_section[i], b, &mangled);
    for s in lib_section.iter_mut() {
        if matches!(s, Stmt::ExportDecl { .. }) {
            rename_binding(s, b, &mangled);
        }
    }
    if rebinds_elsewhere(ast, lib_section, lib_expr_offset, i, b) {
        moves.sites.insert(b.to_string(), mangled.clone());
    } else {
        moves.blind.insert(b.to_string(), mangled.clone());
    }
    rename_in_anns(ast, lib_section, lib_expr_offset, b, &mangled);
    Ok(())
}

fn rename_binding(s: &mut Stmt, binding: &str, mangled: &str) {
    // the export clause keeps handing the binding on under its source
    // spelling
    if let Stmt::ExportDecl {
        named,
        source: None,
        ..
    } = s
    {
        for (local, exported) in named.iter_mut() {
            if local == binding {
                exported.get_or_insert_with(|| binding.to_string());
                *local = mangled.to_string();
            }
        }
        return;
    }
    let Stmt::ImportDecl {
        named,
        default,
        namespace,
        ..
    } = s
    else {
        return;
    };
    for (orig, alias) in named.iter_mut() {
        if alias.as_deref().unwrap_or(orig) == binding {
            *alias = Some(mangled.to_string());
        }
    }
    for slot in [default, namespace] {
        if slot.as_deref() == Some(binding) {
            *slot = Some(mangled.to_string());
        }
    }
}

/// Does the library export binding `b` under its own spelling
/// (`export { b }` or `export { b as b }`)?
fn reexports_as_itself(lib_section: &[Stmt], b: &str) -> bool {
    lib_section.iter().any(|s| {
        matches!(s, Stmt::ExportDecl { named, .. }
        if named.iter().any(|(local, exported)| {
            local == b && exported.as_deref().is_none_or(|e| e == b)
        }))
    })
}

#[cfg(test)]
mod tests {
    use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

    const DEP: &str = "export function helper() { return \"plain\"; }\n";
    const MAIN: &str =
        "import { h2 } from \"./lib.ts\";\nconst helper = \"mine\";\nconsole.log(h2(), helper);\n";

    fn resolve(tag: &str, lib: &str) -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!(
            "torajs-import-bindings-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("dep.ts"), DEP).unwrap();
        std::fs::write(dir.join("lib.ts"), lib).unwrap();
        std::fs::write(dir.join("main.ts"), MAIN).unwrap();
        let tokens = crate::lexer::tokenize(MAIN).unwrap();
        let mut ast = crate::parser::parse(MAIN, &tokens).unwrap();
        let entry = dir.join("main.ts");
        let out = resolve_imports(&mut ast, &dir, Some(&entry), DEFAULT_CONDITIONS).map(|_| ());
        let _ = std::fs::remove_dir_all(&dir);
        out
    }

    #[test]
    fn type_param_inside_its_own_decl_renames() {
        let lib = "import { helper } from \"./dep.ts\";\n\
                   export function id<helper>(x: helper): helper { return x; }\n\
                   export function h2() { return helper() + id(\"!\"); }\n";
        assert_eq!(resolve("decl", lib), Ok(()));
    }

    #[test]
    fn type_param_seen_from_an_arrow_refuses() {
        let lib = "import { helper } from \"./dep.ts\";\n\
                   export function id<helper>(x: helper): helper {\n\
                   const f = (y: helper): helper => y;\n\
                   return f(x);\n\
                   }\n\
                   export function h2() { return helper() + id(\"!\"); }\n";
        let err = resolve("arrow", lib).unwrap_err();
        assert!(err.contains("a type parameter spelled 'helper'"), "{err}");
    }
}
