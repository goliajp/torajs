//! A file's export face as documentation nodes: which top-level
//! statements export what, read from the parsed AST, and each
//! declaration's header read back off the tokens.

use std::collections::{HashMap, HashSet};

use torajs_core::ast::{ExportStar, Stmt};
use torajs_core::parser::{DocTables, StmtGap};

use super::infer::Inference;
use super::model::{self, Node};
use super::overloads::Overloads;
use super::scan::Src;

/// The names a file declares and imports at its top level.
#[derive(Default)]
pub(super) struct Scope {
    pub top: HashSet<String>,
    /// local name -> the module it is imported from and the name it
    /// reads there (`default`, or `*` for a namespace)
    pub imports: HashMap<String, (String, String)>,
}

/// The export nodes of one parsed file, in source order, and the
/// file's top-level names.
pub(super) fn file_nodes(inf: &Inference, tables: &DocTables, src: &Src) -> (Vec<Node>, Scope) {
    let ast = inf.ast;
    let mut locals: HashMap<&str, usize> = HashMap::new();
    let mut imports: HashMap<&str, (&str, &str)> = HashMap::new();
    // a top-level variable's name token and its statement's end
    let mut vars: HashMap<&str, (usize, usize)> = HashMap::new();
    for (gi, g) in tables.stmt_gaps.iter().enumerate() {
        let s = match &ast.stmts[g.stmt] {
            Stmt::ExportDecl { inner: Some(d), .. } => &**d,
            Stmt::ImportDecl {
                default,
                namespace,
                named,
                source,
                ..
            } => {
                if let Some(n) = default {
                    imports.insert(n.as_str(), (source.as_str(), "default"));
                }
                if let Some(n) = namespace {
                    imports.insert(n.as_str(), (source.as_str(), "*"));
                }
                for (o, a) in named {
                    let local = a.as_ref().unwrap_or(o);
                    imports.insert(local.as_str(), (source.as_str(), o.as_str()));
                }
                continue;
            }
            s => s,
        };
        decl_names(s, &mut |n| {
            locals.insert(n, gi);
        });
        if matches!(s, Stmt::LetDecl { .. } | Stmt::Multi(_)) {
            let (ti, tj) = (src.tok_at(g.start), src.tok_at(g.end));
            let kw = model::keyword_at(src, ti + usize::from(src.t(ti) == "export"), tj);
            decl_names(s, &mut |n| {
                if let Some(at) = (kw + 1..tj).find(|&k| src.t(k) == n) {
                    vars.insert(n, (at, tj));
                }
            });
        }
    }
    let overloads = Overloads::of(ast, tables, src);
    // local name -> the names it is exported under by `export { … }`
    let mut pending: HashMap<usize, Vec<(String, String)>> = HashMap::new();
    let mut out = Vec::new();
    for g in &tables.stmt_gaps {
        let Stmt::ExportDecl {
            inner: None,
            named,
            type_named,
            default_expr: None,
            source: None,
            star: None,
            ..
        } = &ast.stmts[g.stmt]
        else {
            continue;
        };
        for (orig, alias) in named.iter().chain(type_named) {
            let exported = alias.clone().unwrap_or_else(|| orig.clone());
            if let Some(&gi) = locals.get(orig.as_str()) {
                // an overloaded function is exported as its signatures
                let at = overloads.of_impl(gi).unwrap_or(std::slice::from_ref(&gi));
                for &si in at {
                    pending
                        .entry(si)
                        .or_default()
                        .push((orig.clone(), exported.clone()));
                }
                continue;
            }
            let mut n = clause_node(src, g, "reexport", orig, exported);
            if let Some((from, name)) = imports.get(orig.as_str()) {
                n.from = Some(from.to_string());
                n.imported = Some(name.to_string());
            }
            out.push((g.start, n));
        }
    }
    for (gi, g) in tables.stmt_gaps.iter().enumerate() {
        if overloads.of_impl(gi).is_some() {
            continue;
        }
        let names = pending.remove(&gi).unwrap_or_default();
        stmt_nodes(inf, src, g, names, &mut out);
    }
    out.sort_by_key(|(at, _)| *at);
    let typed = |at: usize, end: usize| {
        super::simple::var_typed(src, at, end, &|name| vars.get(name).copied())
    };
    let nodes = out
        .into_iter()
        .map(|(_, mut n)| {
            if n.kind == "variable" {
                n.has_type = typed(n.header.0, n.toks.1);
            }
            n
        })
        .collect();
    let scope = Scope {
        top: locals.keys().map(|n| n.to_string()).collect(),
        imports: imports
            .into_iter()
            .map(|(l, (s, n))| (l.to_string(), (s.to_string(), n.to_string())))
            .collect(),
    };
    (nodes, scope)
}

/// The nodes one top-level statement contributes, `names` being the
/// `export { … }` names its declarations are exported under.
fn stmt_nodes(
    inf: &Inference,
    src: &Src,
    g: &StmtGap,
    names: Vec<(String, String)>,
    out: &mut Vec<(u32, Node)>,
) {
    let (ti, tj) = (src.tok_at(g.start), src.tok_at(g.end));
    let extra = |n: &str| -> Vec<String> {
        names
            .iter()
            .filter(|(o, _)| o == n)
            .map(|(_, e)| e.clone())
            .collect()
    };
    let mut nodes: Vec<Node> = Vec::new();
    match &inf.ast.stmts[g.stmt] {
        Stmt::ExportDecl { inner: Some(d), .. } => {
            for mut n in describe(inf, src, d, ti + 1, tj) {
                n.exported_as = vec![n.name.clone()];
                n.exported_as.extend(extra(&n.name));
                nodes.push(n);
            }
        }
        Stmt::ExportDecl {
            default_expr: Some(_),
            ..
        } => nodes.push(default_node(src, ti + 2, tj)),
        Stmt::ExportDecl {
            star: Some(star),
            source: Some(from),
            ..
        } => {
            let mut n = match star {
                // binds no name of its own: the names are the other module's
                ExportStar::All => Node {
                    exported_as: Vec::new(),
                    ..clause_node(src, g, "reexport", "", String::new())
                },
                ExportStar::AsNamespace(ns) => Node {
                    imported: Some("*".to_string()),
                    ..clause_node(src, g, "namespaceReexport", ns, ns.clone())
                },
            };
            n.from = Some(from.clone());
            nodes.push(n);
        }
        Stmt::ExportDecl {
            named,
            type_named,
            source: Some(from),
            ..
        } => {
            for (orig, alias) in named.iter().chain(type_named) {
                let exported = alias.clone().unwrap_or_else(|| orig.clone());
                let mut n = clause_node(src, g, "reexport", orig, exported);
                n.from = Some(from.clone());
                n.imported = Some(orig.clone());
                nodes.push(n);
            }
        }
        Stmt::ExportDecl { .. } => {}
        s if !names.is_empty() => {
            for mut n in describe(inf, src, s, ti, tj) {
                n.exported_as = extra(&n.name);
                if !n.exported_as.is_empty() {
                    nodes.push(n);
                }
            }
        }
        _ => {}
    }
    let doc = src.doc_before(g.gap_start, g.start);
    let (line, col) = src.line_col(g.start);
    for mut n in nodes {
        if n.doc.is_none() {
            n.doc = doc.clone();
        }
        (n.line, n.col) = (line, col);
        n.toks = (ti, tj);
        out.push((g.start, n));
    }
}

/// A node for an export clause that declares nothing itself.
fn clause_node(src: &Src, g: &StmtGap, kind: &'static str, name: &str, exported: String) -> Node {
    let (ti, mut tj) = (src.tok_at(g.start), src.tok_at(g.end));
    while tj > ti && src.t(tj - 1) == ";" {
        tj -= 1;
    }
    Node {
        kind,
        name: name.to_string(),
        exported_as: vec![exported],
        signature: src.slice(ti, tj),
        toks: (ti, src.tok_at(g.end)),
        ..Node::default()
    }
}

/// `export default …`, whose value starts at token `head`.
fn default_node(src: &Src, head: usize, end: usize) -> Node {
    let kw = model::keyword_at(src, head, end);
    let mut n = match src.t(kw) {
        "function" => model::function_node(src, head, end),
        "class" => model::body_node(src, head, kw, end),
        _ => {
            let mut stop = end;
            while stop > head && src.t(stop - 1) == ";" {
                stop -= 1;
            }
            Node {
                kind: "default",
                name: "default".to_string(),
                signature: format!("default {}", src.slice(head, stop)),
                ..Node::default()
            }
        }
    };
    n.exported_as = vec!["default".to_string()];
    n
}

/// The nodes for the declaration `d`, whose tokens are `head..end`.
fn describe(inf: &Inference, src: &Src, d: &Stmt, head: usize, end: usize) -> Vec<Node> {
    let kw = model::keyword_at(src, head, end);
    match (src.t(kw), d) {
        ("enum" | "class" | "interface", _) => vec![model::body_node(src, head, kw, end)],
        // an overload signature parses to an empty block
        ("function", Stmt::FnDecl { .. } | Stmt::AmbientDecl { .. } | Stmt::Block(_)) => {
            let mut n = model::function_node(src, head, end);
            inf.function(src, d, &mut n);
            vec![n]
        }
        (_, Stmt::TypeDecl { .. }) => vec![model::type_alias_node(src, head, kw, end)],
        (_, Stmt::LetDecl { .. } | Stmt::Multi(_) | Stmt::AmbientDecl { .. }) => {
            let mut names = Vec::new();
            decl_names(d, &mut |n| names.push(n));
            names
                .into_iter()
                .filter_map(|n| model::variable_node(src, kw, end, n))
                .map(|mut n| {
                    if n.ty.is_none() {
                        inf.variable(src, d, n.header.0, end, &mut n);
                    }
                    n
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The names a top-level declaration binds.
fn decl_names<'a>(s: &'a Stmt, f: &mut impl FnMut(&'a str)) {
    match s {
        Stmt::FnDecl { name, .. }
        | Stmt::ClassDecl { name, .. }
        | Stmt::LetDecl { name, .. }
        | Stmt::TypeDecl { name, .. }
        | Stmt::AmbientDecl { name, .. } => f(name),
        Stmt::Multi(list) => list.iter().for_each(|d| decl_names(d, f)),
        _ => {}
    }
}
