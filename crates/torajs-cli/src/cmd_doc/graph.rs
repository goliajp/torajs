//! The modules `tr doc` reads and the names each one exports, linked
//! as ECMA-262 links a module's exports (§16.2.1.6.2 GetExportedNames,
//! §16.2.1.6.3 ResolveExport): `export *` passes on every name of the
//! other module but `default` and the ones the module exports itself,
//! a name two `export *` give with different bindings is ambiguous and
//! exported by neither, and a cycle of `export *` ends where it began.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use torajs_core::lexer::{Span, Spanned};
use torajs_target::Profile;

use super::extract::Scope;
use super::model::{Member, Node};
use super::scan::Src;

/// The module a specifier names: one `tr doc` reads, or one it does
/// not (a built-in, a package it cannot find, a data file), known only
/// by name.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum Target {
    Module(usize),
    Opaque(String),
}

/// A name a module exports: a binding of its own, or one it passes on
/// from `target` (`*` reads the target's namespace).
enum Entry {
    Local {
        binding: String,
        nodes: Vec<usize>,
    },
    Indirect {
        target: Target,
        import: String,
        node: usize,
    },
}

pub(super) struct Module {
    pub shown: String,
    pub text: String,
    pub tokens: Vec<Spanned>,
    pub type_spans: Vec<Span>,
    pub nodes: Vec<Node>,
    pub scope: Scope,
    path: PathBuf,
    deps: HashMap<String, Target>,
    exports: Vec<(String, Entry)>,
    /// each `export *`: its target and its node
    stars: Vec<(Target, usize)>,
}

impl Module {
    pub fn src(&self) -> Src<'_> {
        Src::new(&self.text, &self.tokens, &self.type_spans)
    }

    pub fn dep(&self, spec: &str) -> Option<&Target> {
        self.deps.get(spec)
    }
}

/// Where a name resolves: the binding (its module, its name there)
/// and the nodes that document it.
#[derive(Clone)]
pub(super) struct Found {
    pub key: (Target, String),
    pub module: usize,
    pub nodes: Vec<usize>,
}

pub(super) enum Resolution {
    None,
    Ambiguous,
    Found(Found),
    /// not found, past an `export *` of a module `tr doc` does not
    /// read, which may export the name
    Unknown,
}

#[derive(Default)]
pub(super) struct Graph {
    pub modules: Vec<Module>,
    by_path: HashMap<PathBuf, usize>,
    cwd: PathBuf,
    /// whether a module's nodes get the types its declarations leave out
    infer: bool,
}

impl Graph {
    pub fn new(infer: bool) -> Self {
        let cwd = std::env::current_dir()
            .and_then(|d| d.canonicalize())
            .unwrap_or_default();
        Graph {
            cwd,
            infer,
            ..Graph::default()
        }
    }

    /// Reads the file at `path` once, shown as `shown` or else by its
    /// path from the current directory.
    pub fn load(&mut self, path: &Path, shown: Option<String>) -> Result<usize, String> {
        let canon = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(&id) = self.by_path.get(&canon) {
            return Ok(id);
        }
        let shown = shown.unwrap_or_else(|| {
            let rel = canon.strip_prefix(&self.cwd).unwrap_or(&canon);
            rel.display().to_string()
        });
        let parsed = super::parse_file(path, &shown, self.infer)?;
        let id = self.modules.len();
        self.modules.push(Module {
            shown,
            text: parsed.text,
            tokens: parsed.tokens,
            type_spans: parsed.type_spans,
            nodes: parsed.nodes,
            scope: parsed.scope,
            path: canon.clone(),
            deps: HashMap::new(),
            exports: Vec::new(),
            stars: Vec::new(),
        });
        self.by_path.insert(canon, id);
        Ok(id)
    }

    /// Resolves what every module re-exports from, reading the modules
    /// that names, and with `imports` what each imports too; then
    /// builds each module's export entries. A relative re-export that
    /// names no file is an error, as it is to `tr build`.
    pub fn link(&mut self, imports: bool) -> Result<(), String> {
        let mut i = 0;
        while i < self.modules.len() {
            let m = &self.modules[i];
            let mut specs: Vec<(String, bool)> = (m.nodes.iter())
                .filter_map(|n| n.from.clone())
                .map(|s| (s, true))
                .collect();
            if imports {
                specs.extend(m.scope.imports.values().map(|(s, _)| (s.clone(), false)));
            }
            for (spec, strict) in specs {
                if !self.modules[i].deps.contains_key(&spec) {
                    let t = self.target(i, &spec, strict)?;
                    self.modules[i].deps.insert(spec, t);
                }
            }
            i += 1;
        }
        for m in &mut self.modules {
            (m.exports, m.stars) = entries(&m.nodes, &m.deps);
        }
        self.check_indirect()
    }

    /// ResolveExport of each name a module passes on by name from a
    /// module `tr doc` reads, as linking does before a module runs
    /// (§16.2.1.6.4 InitializeEnvironment step 1): a name that does not
    /// resolve, or resolves ambiguously, is an error, as it is to
    /// `tr build`.
    fn check_indirect(&self) -> Result<(), String> {
        for (i, m) in self.modules.iter().enumerate() {
            for (e, entry) in &m.exports {
                let Entry::Indirect {
                    target: Target::Module(_),
                    import,
                    node,
                } = entry
                else {
                    continue;
                };
                if import == "*" {
                    continue;
                }
                if matches!(
                    self.resolve(i, e, &mut Vec::new()),
                    Resolution::None | Resolution::Ambiguous
                ) {
                    let spec = m.nodes[*node].from.as_deref().unwrap_or_default();
                    return Err(format!(
                        "{}: `{spec}`: requested binding '{import}' does not resolve \
                         (missing, ambiguous or circular export)",
                        m.shown
                    ));
                }
            }
        }
        Ok(())
    }

    fn target(&mut self, i: usize, spec: &str, strict: bool) -> Result<Target, String> {
        let m = &self.modules[i];
        let base = m.path.parent().unwrap_or(Path::new("/"));
        let shown = m.shown.clone();
        let found = torajs_core::modules::find_import(base, spec, Profile::Native.conditions());
        match found {
            Ok(Some(p)) if p.is_file() && super::script_dialect(&p).is_some() => {
                Ok(Target::Module(self.load(&p, None)?))
            }
            Ok(Some(p)) => Ok(Target::Opaque(p.display().to_string())),
            Ok(None) if strict && (spec.starts_with('.') || spec.starts_with('/')) => {
                Err(format!("{shown}: `{spec}`: no such module"))
            }
            Err(e) if strict => Err(format!("{shown}: {e}")),
            _ => Ok(Target::Opaque(spec.to_string())),
        }
    }

    /// GetExportedNames: the names module `m` exports, in order.
    pub fn exported_names(&self, m: usize, seen: &mut Vec<usize>) -> Vec<String> {
        if seen.contains(&m) {
            return Vec::new();
        }
        seen.push(m);
        let module = &self.modules[m];
        let mut names: Vec<String> = Vec::new();
        for (e, _) in &module.exports {
            if !names.contains(e) {
                names.push(e.clone());
            }
        }
        for (t, _) in &module.stars {
            let Target::Module(t) = t else { continue };
            for n in self.exported_names(*t, seen) {
                if n != "default" && !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        names
    }

    /// ResolveExport: where the name `name` of module `m` is bound.
    /// An `export *` of a module `tr doc` does not read may give any
    /// name: a name no other star gives is then unknown.
    pub fn resolve(&self, m: usize, name: &str, seen: &mut Vec<(usize, String)>) -> Resolution {
        if seen.iter().any(|(sm, sn)| *sm == m && sn == name) {
            return Resolution::None;
        }
        seen.push((m, name.to_string()));
        let module = &self.modules[m];
        if let Some((_, entry)) = module.exports.iter().find(|(e, _)| e == name) {
            return match entry {
                Entry::Local { binding, nodes } => Resolution::Found(Found {
                    key: (Target::Module(m), binding.clone()),
                    module: m,
                    nodes: nodes.clone(),
                }),
                Entry::Indirect {
                    target: Target::Module(t),
                    import,
                    ..
                } if import != "*" => self.resolve(*t, import, seen),
                Entry::Indirect {
                    target,
                    import,
                    node,
                } => Resolution::Found(Found {
                    key: (target.clone(), import.clone()),
                    module: m,
                    nodes: vec![*node],
                }),
            };
        }
        if name == "default" {
            return Resolution::None;
        }
        let mut star: Option<Found> = None;
        let mut unknown = false;
        for (t, _) in &module.stars {
            let Target::Module(t) = t else {
                unknown = true;
                continue;
            };
            match self.resolve(*t, name, seen) {
                Resolution::Ambiguous => return Resolution::Ambiguous,
                Resolution::None => {}
                Resolution::Unknown => unknown = true,
                Resolution::Found(f) => match &star {
                    None => star = Some(f),
                    Some(s) if s.key != f.key => return Resolution::Ambiguous,
                    Some(_) => {}
                },
            }
        }
        match star {
            Some(f) => Resolution::Found(f),
            None if unknown => Resolution::Unknown,
            None => Resolution::None,
        }
    }

    /// Every name module `m` exports that resolves, with its binding.
    pub fn bindings(&self, m: usize) -> Vec<(String, Found)> {
        let mut out = Vec::new();
        for n in self.exported_names(m, &mut Vec::new()) {
            if let Resolution::Found(f) = self.resolve(m, &n, &mut Vec::new()) {
                out.push((n, f));
            }
        }
        out
    }

    /// The nodes `tr doc` prints for module `m`: its own, each
    /// `export *` followed by the nodes of the names it passes on, and
    /// each namespace re-export with the target's names as members.
    pub fn file_nodes(&self, m: usize) -> Vec<Node> {
        let module = &self.modules[m];
        let own: Vec<&str> = module.exports.iter().map(|(e, _)| e.as_str()).collect();
        // per `export *`, the names it gives, grouped by binding nodes
        let mut given: Vec<Vec<(Found, Vec<String>)>> = vec![Vec::new(); module.stars.len()];
        for (n, f) in self.bindings(m) {
            if own.contains(&n.as_str()) {
                continue;
            }
            // the first `export *` that gives it, the stars asked in
            // turn with one resolve set, as ResolveExport asks them
            let mut seen = vec![(m, n.clone())];
            let by = module.stars.iter().position(|(t, _)| {
                matches!(t, Target::Module(t)
                    if matches!(self.resolve(*t, &n, &mut seen), Resolution::Found(_)))
            });
            let Some(si) = by else { continue };
            let list = &mut given[si];
            match list
                .iter_mut()
                .find(|(g, _)| g.module == f.module && g.nodes == f.nodes)
            {
                Some((_, names)) => names.push(n),
                None => list.push((f, vec![n])),
            }
        }
        let mut out = Vec::new();
        for (i, n) in module.nodes.iter().enumerate() {
            out.push(self.with_members(m, n));
            let Some(si) = module.stars.iter().position(|(_, at)| *at == i) else {
                continue;
            };
            for (f, names) in &given[si] {
                for &k in &f.nodes {
                    let mut c = self.with_members(f.module, &self.modules[f.module].nodes[k]);
                    c.exported_as = names.clone();
                    c.from = n.from.clone();
                    c.defined_in = Some(self.modules[f.module].shown.clone());
                    out.push(c);
                }
            }
        }
        out
    }

    /// `n` of module `m`, a namespace re-export given the names of the
    /// module it reads as members.
    fn with_members(&self, m: usize, n: &Node) -> Node {
        let mut c = n.clone();
        if n.kind != "namespaceReexport" {
            return c;
        }
        let dep = n.from.as_deref().and_then(|s| self.modules[m].dep(s));
        let Some(&Target::Module(t)) = dep else {
            return c;
        };
        for (name, f) in self.bindings(t) {
            for &k in &f.nodes {
                let d = &self.modules[f.module].nodes[k];
                c.members.push(Member {
                    kind: d.kind,
                    name: name.clone(),
                    signature: d.signature.clone(),
                    visibility: "public",
                    doc: d.doc.clone(),
                    ..Member::default()
                });
            }
        }
        c
    }
}

/// A module's export entries and its `export *` targets with the node index.
type Exports = (Vec<(String, Entry)>, Vec<(Target, usize)>);

/// A module's export entries and `export *` targets, from its nodes.
fn entries(nodes: &[Node], deps: &HashMap<String, Target>) -> Exports {
    let mut exports: Vec<(String, Entry)> = Vec::new();
    let mut stars = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let target = n.from.as_ref().and_then(|s| deps.get(s)).cloned();
        match (n.kind, target) {
            ("reexport", Some(t)) if n.name.is_empty() => stars.push((t, i)),
            ("reexport" | "namespaceReexport", Some(target)) => {
                for e in &n.exported_as {
                    let import = n.imported.clone().unwrap_or_else(|| n.name.clone());
                    exports.push((
                        e.clone(),
                        Entry::Indirect {
                            target: target.clone(),
                            import,
                            node: i,
                        },
                    ));
                }
            }
            _ => {
                let binding = if n.kind == "default" {
                    "*default*".to_string()
                } else {
                    n.name.clone()
                };
                for e in &n.exported_as {
                    match exports.iter_mut().find(|(x, _)| x == e) {
                        Some((_, Entry::Local { nodes, .. })) => nodes.push(i),
                        _ => exports.push((
                            e.clone(),
                            Entry::Local {
                                binding: binding.clone(),
                                nodes: vec![i],
                            },
                        )),
                    }
                }
            }
        }
    }
    (exports, stars)
}
