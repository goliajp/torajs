//! The resolver's namespace tables — the four per-BFS maps a
//! namespace request (`import * as ns`, a dynamic-import candidate,
//! an `export * as ns from`) writes as its walk goes and the final
//! splice reads. Lifted out of `resolve_imports`'s locals when that
//! function reached the size limit (rotation 645); the docs are the
//! ones the locals carried.

use std::collections::HashMap;
use std::path::PathBuf;

use super::NsAccum;

mod star_names;
pub(super) use star_names::ExportTables;

#[derive(Default)]
pub(super) struct NsTables {
    /// Dynamic-import namespace aliases (`__dyn_ns_c<k>`) whose module
    /// was already walked under an earlier alias: no BFS accum exists
    /// for them, so their top-level namespace literal is built from
    /// the fields remembered per path
    /// (`namespace_objlit::materialize_pending_namespaces`).
    pub(super) dyn_ns_repeat: Vec<(String, Vec<(String, String)>)>,
    /// Field lists remembered per path so a second `import("...")` of
    /// an already-visited module (its request is sentinel-deduped to
    /// nothing) still gets its binding.
    pub(super) fields_by_path: HashMap<PathBuf, Vec<(String, String)>>,
    /// The alias a module's OWN namespace object was first walked
    /// under — a static `import * as ns` binding or a `__dyn_ns_c<k>`
    /// candidate. A star-feed walk pours into another module's object
    /// and records nothing. §16.2.1.5.3 GetModuleNamespace answers one
    /// object per module, so a later `import()` of the path shares it.
    pub(super) alias_by_path: HashMap<PathBuf, String>,
    /// `__dyn_ns_c<k>` repeat aliases → the earlier alias whose
    /// namespace object their eval fn hands out instead of minting
    /// its own literal.
    pub(super) dyn_ns_shared: HashMap<String, String>,
    /// Namespace object fields, keyed by the ALIAS rather than the
    /// module — a lib's `export * from "m"` pours m's exports into the
    /// same namespace, and m is a work item popped later.
    pub(super) accums: HashMap<String, NsAccum>,
    /// Discovery order of the aliases, for
    /// `materialize_pending_namespaces`.
    pub(super) order: Vec<String>,
    /// `(later, first)`: a later static namespace alias of a module
    /// whose object already exists under `first`
    /// (`repeat_request::share_repeat_namespace`). Its reads follow
    /// `first` like a repeat alias's, but `later` is the importer's
    /// own import binding, so module scope never counts it foreign.
    pub(super) shared: Vec<(String, String)>,
    /// Every loaded module's export entries, for [`Self::settle_star_names`].
    pub(super) exports: ExportTables,
}

impl NsTables {
    /// The field of the namespace object `alias` that holds a CommonJS
    /// file's snapshot (`cjs::esm_import`), when `alias` is the file's:
    /// what an `import()` of the file answers.
    pub(super) fn cjs_snapshot_field(&self, alias: &str) -> Option<&str> {
        let (path, _) = self.alias_by_path.iter().find(|(_, a)| *a == alias)?;
        if !super::cjs::is_commonjs(path) {
            return None;
        }
        // a CommonJS file's namespace always carries its snapshot field;
        // answering the bare namespace instead would hand out the internal
        // `__cjsio*_ns` keys as the import's value
        let fields = (self.accums.get(alias))
            .expect("a CommonJS namespace alias has its field list")
            .fields();
        let field = (fields.iter())
            .map(|(face, _)| face.as_str())
            .find(|face| super::cjs::is_snapshot_field(face))
            .expect("a CommonJS namespace carries its snapshot field");
        Some(field)
    }

    /// Settle each namespace object whose module is known: the names
    /// `export *` clauses make ambiguous leave (`star_names`), and the
    /// field list a later request of the module binds becomes the whole
    /// object, star-fed fields included — the walk remembered only the
    /// module's own.
    pub(super) fn settle_star_names(&mut self) {
        let root_of = |alias: &str| {
            let mut paths = (self.alias_by_path.iter()).filter(|(_, a)| *a == alias);
            match (paths.next(), paths.next()) {
                (Some((p, _)), None) => Some(p.clone()),
                _ => None,
            }
        };
        let roots: Vec<(String, PathBuf)> = (self.accums.keys())
            .filter_map(|a| Some((a.clone(), root_of(a)?)))
            .collect();
        let repeats: Vec<Option<PathBuf>> = (self.dyn_ns_repeat.iter())
            .map(|(a, _)| root_of(self.dyn_ns_shared.get(a)?))
            .collect();
        for (path, fields) in self.fields_by_path.iter_mut() {
            fields.retain(|(face, _)| !self.exports.ambiguous(path, face));
        }
        for (alias, path) in roots {
            let settled = self.exports.settle(&path, &self.accums[&alias]);
            self.fields_by_path.insert(path, settled.fields().to_vec());
            self.accums.insert(alias, settled);
        }
        for ((_, fields), path) in self.dyn_ns_repeat.iter_mut().zip(repeats) {
            if let Some(whole) = path.and_then(|p| self.fields_by_path.get(&p)) {
                *fields = whole.clone();
            }
        }
    }
}
