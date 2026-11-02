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

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::ast::ann_rewrite::{AnnRewrite, rewrite_anns};
use crate::ast::{Ast, Stmt};
use crate::modules::resolve_state::ResolveState;
use crate::ssa_lower_generics_monomorph::substitute_in_ann;

use super::class_rename::{rename_in_anns, type_param_shadows};
use super::refs::{read_names, rebinds_elsewhere, rewrite_lib_ref_sites, rewrite_lib_refs};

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
    let memory = import_mangles_by_path
        .entry(target_path.to_path_buf())
        .or_default();
    let mut blind: HashMap<String, String> = HashMap::new();
    let mut sites: HashMap<String, String> = HashMap::new();
    let mut values: Option<HashSet<String>> = None;
    for i in 0..lib_section.len() {
        let Stmt::ImportDecl {
            source,
            named,
            default,
            namespace,
            type_only: false,
            ..
        } = &lib_section[i]
        else {
            continue;
        };
        if crate::modules::is_builtin_module_source(source) {
            continue;
        }
        let mut bindings: Vec<(Option<&str>, &str)> = Vec::new();
        for (orig, alias) in named {
            bindings.push((Some(orig.as_str()), alias.as_deref().unwrap_or(orig)));
        }
        bindings.extend(default.iter().map(|d| (None, d.as_str())));
        bindings.extend(namespace.iter().map(|n| (None, n.as_str())));
        if bindings.is_empty() {
            continue;
        }
        let values = values.get_or_insert_with(|| read_names(ast, lib_expr_offset));
        let source = source.clone();
        let path = crate::modules::resolve_path(target_dir, &source, conditions).ok();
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
        let apart: Vec<bool> = candidates.iter().map(|(_, b)| lib_apart(b)).collect();
        let fresh = fresh.into_iter().map(|(_, b)| b).filter(|b| read(b));
        seed.bind_lib_values(fresh, path.as_deref());
        for ((orig, b), lib_apart) in candidates.into_iter().zip(apart) {
            let same_landing = orig.as_deref().is_some_and(|o| {
                path.as_ref()
                    .and_then(|p| landed.get(p))
                    .and_then(|l| l.get(o))
                    .is_some_and(|l| *l == b)
            });
            let held = memory.contains_key(&b) || seed.hard.contains(&b);
            let reserved_elsewhere = seed
                .reserved
                .get(&b)
                .is_some_and(|p| Some(p) != path.as_ref());
            // the entry's import of the spelling may resolve to this very
            // binding through the library's own `export { b }` (reached by
            // an `export *` chain), so a reservation alone does not set them
            // apart there
            let reserved_apart = reserved_elsewhere && !reexports_as_itself(lib_section, &b);
            if !(held || reserved_apart || lib_apart) || same_landing {
                continue;
            }
            if let Some(ann) = ambiguous_ann(ast, lib_section, lib_expr_offset, &b) {
                return Err(format!(
                    "import {source}: the binding '{b}' must be renamed apart from the \
                     program's top-level '{b}', but the annotation '{ann}' could name \
                     either it or a type parameter spelled '{b}'"
                ));
            }
            let mangled = memory
                .entry(b.clone())
                .or_insert_with(|| {
                    *mangle_seq += 1;
                    format!("__m{}_{b}", *mangle_seq)
                })
                .clone();
            rename_binding(&mut lib_section[i], &b, &mangled);
            for s in lib_section.iter_mut() {
                if matches!(s, Stmt::ExportDecl { .. }) {
                    rename_binding(s, &b, &mangled);
                }
            }
            if rebinds_elsewhere(ast, lib_section, lib_expr_offset, i, &b) {
                sites.insert(b.clone(), mangled.clone());
            } else {
                blind.insert(b.clone(), mangled.clone());
            }
            rename_in_anns(ast, lib_section, lib_expr_offset, &b, &mangled);
        }
    }
    if !blind.is_empty() {
        rewrite_lib_refs(ast, lib_expr_offset, &blind);
    }
    if !sites.is_empty() {
        rewrite_lib_ref_sites(ast, lib_section, lib_expr_offset, &sites);
    }
    Ok(())
}

/// A same-named type parameter is the one shape the annotation
/// rewrite cannot always place: the statement walk leaves a decl
/// declaring it alone, but an arena annotation (an arrow's params, an
/// `as`, a `new` type argument) carries no enclosing decl, and a
/// skipped decl may still name the value through `typeof`. Either
/// spelling could be the binding or the parameter, so the program is
/// refused rather than retyped silently.
fn ambiguous_ann(
    ast: &mut Ast,
    lib_section: &mut [Stmt],
    lib_expr_offset: usize,
    binding: &str,
) -> Option<String> {
    if !type_param_shadows(lib_section, binding) {
        return None;
    }
    let in_arena = Mentions::new(binding, false);
    rewrite_anns(ast, &mut [], lib_expr_offset, &in_arena);
    let via_typeof = Mentions::new(binding, true);
    let end = ast.exprs.len();
    rewrite_anns(ast, lib_section, end, &via_typeof);
    in_arena.hit.into_inner().or(via_typeof.hit.into_inner())
}

/// A read-only annotation walk over every decl: the first annotation
/// naming `word` (only through `typeof` when `typeof_only`).
struct Mentions<'a> {
    word: &'a str,
    typeof_only: bool,
    hit: RefCell<Option<String>>,
}

impl<'a> Mentions<'a> {
    fn new(word: &'a str, typeof_only: bool) -> Self {
        Mentions {
            word,
            typeof_only,
            hit: RefCell::new(None),
        }
    }
}

impl AnnRewrite for Mentions<'_> {
    fn skips(&self, _type_params: &[String]) -> bool {
        false
    }

    fn rewrite(&self, ann: &str) -> Option<String> {
        let subst = [(self.word.to_string(), format!("{}_", self.word))];
        let names = substitute_in_ann(ann, &subst) != ann;
        if names && (!self.typeof_only || ann.contains("typeof")) {
            self.hit.borrow_mut().get_or_insert_with(|| ann.to_string());
        }
        None
    }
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
