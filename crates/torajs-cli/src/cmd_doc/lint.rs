//! `tr doc --lint`: the rules of `deno doc --lint` over every
//! declaration the inputs export, wherever it is declared.
//! - missing-jsdoc: an exported declaration, or a member a caller can
//!   reach (not a call signature, an enum member, a private property,
//!   a constructor that is private or takes nothing), without a JSDoc
//!   description (a `@deprecated` with text counts as one);
//! - missing-explicit-type: a variable, property or index signature
//!   whose type is neither written nor read off its initializer;
//! - missing-return-type: a function or method with no return type
//!   written whose body returns a value (one that returns none
//!   returns `void`), or that has no body;
//! - private-type-ref: a type an exported declaration names that the
//!   inputs do not export.
//!
//! `@ignore` or `@internal` in a declaration's JSDoc skips it.

use std::collections::HashSet;
use std::fmt;

use super::graph::{Graph, Resolution, Target};
use super::model::{Member, Node};
use super::scan::Src;
use super::simple::is_ident;

pub(super) struct Diag {
    path: String,
    line: u32,
    col: u32,
    code: &'static str,
    message: String,
}

impl fmt::Display for Diag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "error[{}]: {}\n  --> {}:{}:{}",
            self.code, self.message, self.path, self.line, self.col
        )?;
        if self.code == "private-type-ref" {
            write!(
                f,
                "\n  hint: make the referenced type public or remove the reference"
            )?;
        }
        Ok(())
    }
}

/// Words that may stand between a declaration's start and its name.
const MODIFIERS: [&str; 27] = [
    "abstract",
    "accessor",
    "async",
    "await",
    "class",
    "const",
    "declare",
    "default",
    "enum",
    "export",
    "function",
    "get",
    "interface",
    "let",
    "module",
    "namespace",
    "new",
    "override",
    "private",
    "protected",
    "public",
    "readonly",
    "set",
    "static",
    "type",
    "using",
    "var",
];

/// The diagnostics for the declarations the modules `roots` export,
/// those of a namespace they export included; sorted by place.
pub(super) fn lint(graph: &Graph, roots: impl Iterator<Item = usize>) -> Vec<Diag> {
    let mut public: HashSet<(Target, String)> = HashSet::new();
    let mut decls: Vec<(usize, usize)> = Vec::new();
    let mut todo: Vec<usize> = roots.collect();
    let mut visited: Vec<usize> = Vec::new();
    while let Some(m) = todo.pop() {
        if visited.contains(&m) {
            continue;
        }
        visited.push(m);
        for (_, f) in graph.bindings(m) {
            for &k in &f.nodes {
                if !decls.contains(&(f.module, k)) {
                    decls.push((f.module, k));
                }
                let n = &graph.modules[f.module].nodes[k];
                if n.kind == "namespaceReexport"
                    && let Some(Target::Module(t)) = n
                        .from
                        .as_deref()
                        .and_then(|s| graph.modules[f.module].dep(s))
                {
                    todo.push(*t);
                }
                // `export default Foo;` makes the declaration `Foo`
                // reachable, whatever else it is exported as
                if n.kind == "default"
                    && let Some(name) = n.signature.strip_prefix("default ")
                    && !name.starts_with(|c: char| c.is_ascii_digit())
                    && name
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
                    && graph.modules[f.module].scope.top.contains(name)
                {
                    public.insert((Target::Module(f.module), name.to_string()));
                }
            }
            public.insert(f.key);
        }
    }
    let mut out = Vec::new();
    for (m, k) in decls {
        let module = &graph.modules[m];
        let src = module.src();
        let mut cx = Cx {
            graph,
            public: &public,
            m,
            src: &src,
            out: &mut out,
        };
        cx.node(&module.nodes[k]);
    }
    out.sort_by(|a, b| (&a.path, a.line, a.col, a.code).cmp(&(&b.path, b.line, b.col, b.code)));
    out.dedup_by(|a, b| {
        (&a.path, a.line, a.col, a.code, &a.message) == (&b.path, b.line, b.col, b.code, &b.message)
    });
    out
}

struct Cx<'g, 'a> {
    graph: &'g Graph,
    public: &'a HashSet<(Target, String)>,
    m: usize,
    src: &'a Src<'g>,
    out: &'a mut Vec<Diag>,
}

impl Cx<'_, '_> {
    fn node(&mut self, n: &Node) {
        if n.kind == "reexport" || ignored(n.doc.as_deref()) {
            return;
        }
        let at = self.ident_at(n.toks.0, n.toks.1, &n.name);
        if !documented(n.doc.as_deref()) {
            self.push(
                at,
                "missing-jsdoc",
                "exported symbol is missing JSDoc documentation",
            );
        }
        match n.kind {
            "function" if !n.has_type => self.push(
                at,
                "missing-return-type",
                "exported function is missing an explicit return type annotation",
            ),
            "variable" if !n.has_type => self.push(
                at,
                "missing-explicit-type",
                "exported symbol is missing an explicit type annotation",
            ),
            "class" | "interface" => self.members(n),
            _ => {}
        }
        if n.kind != "namespaceReexport" {
            self.type_refs(n);
        }
    }

    fn members(&mut self, n: &Node) {
        let class = n.kind == "class";
        for m in &n.members {
            if ignored(m.doc.as_deref()) {
                continue;
            }
            let at = self.ident_at(m.toks.0, m.toks.1, &m.name);
            let (doc, ty) = match m.kind {
                "constructor" => (m.visibility != "private" && m.params > 0, None),
                "property" if class && m.visibility == "private" => (false, None),
                "property" | "indexSignature" => (true, Some(false)),
                "method" | "getter" | "setter" | "constructSignature" => (true, Some(true)),
                _ => (false, None),
            };
            if doc && !documented(m.doc.as_deref()) {
                self.push(
                    at,
                    "missing-jsdoc",
                    "exported symbol is missing JSDoc documentation",
                );
            }
            match ty {
                Some(false) if !m.has_type => self.push(
                    at,
                    "missing-explicit-type",
                    "exported symbol is missing an explicit type annotation",
                ),
                Some(true) if !m.has_type => self.push(
                    at,
                    "missing-return-type",
                    "exported function is missing an explicit return type annotation",
                ),
                _ => {}
            }
        }
    }

    /// private-type-ref for the types `n`'s signature and its reachable
    /// members name. A type alias's or interface's whole text is type;
    /// elsewhere only the annotations, and a class's heading.
    fn type_refs(&mut self, n: &Node) {
        let whole = matches!(n.kind, "typeAlias" | "interface" | "class");
        let mut ranges = vec![(n.sig_toks, whole)];
        for m in n.members.iter().filter(|m| !visible_only(m)) {
            ranges.push((m.toks, n.kind == "interface"));
        }
        let mut seen: HashSet<String> = HashSet::new();
        for ((a, b), whole) in ranges {
            for k in a..b.min(self.src.toks.len()) {
                let name = self.src.t(k);
                if !is_ident(self.src, k)
                    || name == n.name
                    || !(whole || self.src.in_type(k))
                    || (k > 0 && self.src.t(k - 1) == ".")
                    || self.src.t(k + 1) == ":"
                    || (self.src.t(k + 1) == "?" && self.src.t(k + 2) == ":")
                    || n.type_params
                        .iter()
                        .any(|p| p.split_whitespace().next() == Some(name))
                    || !seen.insert(name.to_string())
                {
                    continue;
                }
                if let Some(key) = self.binding_of(name)
                    && !self.public.contains(&key)
                {
                    let shown = n.exported_as.first().unwrap_or(&n.name);
                    let message = format!("public type '{shown}' references private type '{name}'");
                    self.out.push(Diag {
                        path: self.graph.modules[self.m].shown.clone(),
                        line: n.line,
                        col: n.col,
                        code: "private-type-ref",
                        message,
                    });
                }
            }
        }
    }

    /// The binding a name read in this module refers to: a top-level
    /// declaration, or what an import of a module `tr doc` reads names.
    fn binding_of(&self, name: &str) -> Option<(Target, String)> {
        let module = &self.graph.modules[self.m];
        if module.scope.top.contains(name) {
            return Some((Target::Module(self.m), name.to_string()));
        }
        let (spec, imported) = module.scope.imports.get(name)?;
        let Target::Module(t) = module.dep(spec)? else {
            return None;
        };
        if imported == "*" {
            return Some((Target::Module(*t), "*".to_string()));
        }
        match self.graph.resolve(*t, imported, &mut Vec::new()) {
            Resolution::Found(f) => Some(f.key),
            _ => None,
        }
    }

    /// The place of the name `name` in tokens `a..b`, past the
    /// modifiers and decorators before it; `a`'s place when it is not
    /// found there (an alias, an index signature).
    fn ident_at(&self, a: usize, b: usize, name: &str) -> (u32, u32) {
        let src = self.src;
        let mut k = a;
        while k < b {
            let t = src.t(k);
            if t == "@" {
                k += 2;
                while src.t(k) == "." {
                    k += 2;
                }
                if src.t(k) == "(" {
                    k = src.after_bracket(k, b);
                }
                continue;
            }
            if matches!(t, "*" | "?" | "!") {
                k += 1;
                continue;
            }
            let found = if name == "default" {
                !MODIFIERS.contains(&t) && (is_ident(src, k) || t.starts_with('#'))
            } else {
                t == name
            };
            if found {
                return src.line_col(src.toks[k].span.start);
            }
            if !MODIFIERS.contains(&t) {
                break;
            }
            k += 1;
        }
        src.line_col(src.toks.get(a).map_or(0, |t| t.span.start))
    }

    fn push(&mut self, (line, col): (u32, u32), code: &'static str, message: &str) {
        self.out.push(Diag {
            path: self.graph.modules[self.m].shown.clone(),
            line,
            col,
            code,
            message: message.to_string(),
        });
    }
}

/// A private member, whose types the API does not show.
fn visible_only(m: &Member) -> bool {
    m.visibility == "private"
}

/// Whether a JSDoc text describes its declaration: a line before the
/// first tag, or a `@deprecated` tag with text.
fn documented(doc: Option<&str>) -> bool {
    let Some(doc) = doc else {
        return false;
    };
    let mut in_desc = true;
    let mut in_deprecated = false;
    for line in doc.lines().map(str::trim) {
        if let Some(tag) = line.strip_prefix('@') {
            in_desc = false;
            let rest = tag.strip_prefix("deprecated");
            in_deprecated =
                rest.is_some_and(|r| r.is_empty() || r.starts_with(char::is_whitespace));
            if in_deprecated && !rest.unwrap_or("").trim().is_empty() {
                return true;
            }
        } else if (in_desc || in_deprecated) && !line.is_empty() {
            return true;
        }
    }
    false
}

/// Whether a JSDoc text carries `@ignore` or `@internal`.
fn ignored(doc: Option<&str>) -> bool {
    doc.is_some_and(|d| {
        d.lines().map(str::trim).any(|l| {
            ["@ignore", "@internal"].iter().any(|t| {
                l.strip_prefix(t)
                    .is_some_and(|r| r.is_empty() || r.starts_with(char::is_whitespace))
            })
        })
    })
}
