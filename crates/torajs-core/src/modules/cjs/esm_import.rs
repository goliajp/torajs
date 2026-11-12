//! An ES module's import of a CommonJS file.
//!
//! Node evaluates a CommonJS module an ES module imports where the
//! module graph puts it (§16.2.1.5.3.1 InnerModuleEvaluation, the
//! CommonJS module a leaf whose evaluation runs its body), and the
//! importer's bindings read what `module.exports` held when the body
//! finished: `default` is `module.exports`, every other name a property
//! of it then. Bun 1.4 reads the property names the same way, off the
//! evaluated exports, where Node guesses them from the source text
//! beforehand (`cjs-module-lexer`), and refuses an import of a name the
//! guess missed; tr follows Bun there, as the names it would refuse
//! are the program's own (`module.exports = { a: 1 }`). Bun differs in
//! when: it evaluates every CommonJS module an import names before any
//! ES module body runs, to learn the names; tr keeps Node's order.
//!
//! The file walks as a section of its own, the same for every request:
//!
//! ```text
//! const __cjsio<j>: any = __cjs_snapshot(require("<file>"));
//! export default __cjsio<j>.default;
//! export const __cjsio<j>_ns: any = __cjsio<j>;
//! export const <name>: any = __cjs_named(__cjsio<j>, "<name>", "<file>");
//! ```
//!
//! with one `<name>` for each name some import asked for so far. The
//! require is the program's own literal require of the file, so the
//! module evaluates once whoever reaches it first. `__cjs_snapshot`
//! copies the exports' own enumerable properties, and `default`, into
//! a frozen object with a null prototype (the namespace object an
//! `import * as ns` binds, through `__cjsio<j>_ns`); `__cjs_named`
//! throws Bun's `SyntaxError` for a name the exports lacked. It throws
//! when the section initializes the binding, just after the module
//! evaluated, where Bun and Node throw before any module evaluates, and
//! that holds for a name only a module an `import()` reaches asks for
//! too, where Bun rejects that import alone.

use std::path::Path;

use super::missing::js_string;
use crate::ast::{Ast, Stmt};
use crate::modules::work_item::WorkItem;

/// Whether the file `path` is a CommonJS module by its extension: Node
/// and Bun read a `.cjs` (Bun a `.cts`) file as one whatever it holds.
pub(in crate::modules) fn is_commonjs(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "cjs" || e == "cts")
}

/// A request of the CommonJS file `w.path`, the `j`-th an import names:
/// the names it imports join `names`, and a static namespace import
/// becomes an import of `__cjsio<j>_ns` under the namespace's name.
pub(super) fn request(w: &mut WorkItem, j: usize, names: &mut Vec<String>) -> Result<(), String> {
    let file = w.path.display();
    if w.ns_star_feed {
        return Err(format!(
            "export * from {file}: a CommonJS module's names are known only once it ran, \
             and tr does not re-export them through export * yet"
        ));
    }
    for (orig, _) in &w.named {
        if !is_identifier(orig) {
            return Err(format!(
                "import {{ \"{orig}\" }} from {file}: tr imports a CommonJS module's names \
                 that are identifiers only yet"
            ));
        }
        if orig != "default" && !names.contains(orig) {
            names.push(orig.clone());
        }
    }
    // an `import()` candidate keeps its namespace, which is what names
    // it one (`repeat_request::candidate_alias`): its body waits for the
    // import, whose evaluation answers the object's snapshot field
    // (`NsTables::cjs_snapshot_field`)
    if !w.namespace_alias.as_deref().is_some_and(is_candidate)
        && let Some(ns) = w.namespace_alias.take()
    {
        w.named.push((format!("__cjsio{j}_ns"), Some(ns)));
    }
    Ok(())
}

fn is_identifier(s: &str) -> bool {
    let mut cs = s.chars();
    cs.next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && cs.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// Whether the namespace alias `a` is an `import()` candidate's.
fn is_candidate(a: &str) -> bool {
    a.starts_with("__dyn_ns_")
}

/// Whether the export `name` of a CommonJS file's section is its
/// snapshot (`__cjsio<j>_ns`).
pub(in crate::modules) fn is_snapshot_field(name: &str) -> bool {
    (name.strip_prefix("__cjsio"))
        .and_then(|r| r.strip_suffix("_ns"))
        .is_some_and(|j| !j.is_empty() && j.bytes().all(|b| b.is_ascii_digit()))
}

/// The section the CommonJS file `path`, the `j`-th an import names,
/// walks as (module doc), with an export of each of `names`.
pub(super) fn section(
    ast: &mut Ast,
    path: &Path,
    j: usize,
    names: &[String],
) -> Result<Vec<Stmt>, String> {
    let file = js_string(&path.to_string_lossy());
    let mut src = format!(
        "const __cjsio{j}: any = __cjs_snapshot(require({file}));
export default __cjsio{j}.default;
export const __cjsio{j}_ns: any = __cjsio{j};
"
    );
    for n in names {
        src.push_str(&format!(
            "export const {n}: any = __cjs_named(__cjsio{j}, {}, {file});\n",
            js_string(n)
        ));
    }
    crate::parser::entry::synth::parse_synth_source(ast, &src)
        .map_err(|e| format!("import {}: CommonJS section parse: {e}", path.display()))
}

/// `__cjs_snapshot` and `__cjs_named` (module doc). The snapshot's keys
/// are sorted, as a module namespace object's are (§10.4.6.12).
pub(super) const HELPERS: &str = "function __cjs_snapshot(__e: any): any {
  const __s: any = Object.create(null);
  const __ks: string[] = [];
  if ((typeof __e === \"object\" && __e !== null) || typeof __e === \"function\") {
    const __own: string[] = Object.keys(__e);
    for (let __i = 0; __i < __own.length; __i++) {
      if (__own[__i] !== \"default\") {
        __ks.push(__own[__i]);
      }
    }
  }
  __ks.push(\"default\");
  __ks.sort();
  for (let __i = 0; __i < __ks.length; __i++) {
    const __k: string = __ks[__i];
    __s[__k] = __k === \"default\" ? __e : __e[__k];
  }
  Object.defineProperty(__s, Symbol.toStringTag, { value: \"Module\" });
  return Object.freeze(__s);
}
function __cjs_named(__s: any, __k: string, __p: string): any {
  if (!(__k in __s)) {
    throw new SyntaxError(\"Export named '\" + __k + \"' not found in module '\" + __p + \"'.\");
  }
  return __s[__k];
}
";

#[cfg(test)]
mod tests {
    use super::{is_identifier, is_snapshot_field};

    #[test]
    fn an_import_name_is_an_identifier_or_refused() {
        assert!(is_identifier("a"));
        assert!(is_identifier("$_x1"));
        assert!(!is_identifier("a-b"));
        assert!(!is_identifier("1a"));
        assert!(!is_identifier(""));
    }

    #[test]
    fn only_a_section_snapshot_export_is_its_snapshot_field() {
        assert!(is_snapshot_field("__cjsio0_ns"));
        assert!(is_snapshot_field("__cjsio12_ns"));
        assert!(!is_snapshot_field("__cjsio0_n1"));
        assert!(!is_snapshot_field("__cjsio_ns"));
        assert!(!is_snapshot_field("__cjsiox_ns"));
        assert!(!is_snapshot_field("ns"));
    }
}
