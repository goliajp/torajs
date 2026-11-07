//! A file's export face as documentation nodes: which top-level
//! statements export what, read from the parsed AST, and each
//! declaration's header read back off the tokens.

use std::collections::HashMap;

use torajs_core::ast::{Ast, ExportStar, Stmt};
use torajs_core::parser::{DocTables, StmtGap};

use super::infer::Inference;
use super::model::{self, Node};
use super::scan::Src;

/// The export nodes of one parsed file, in source order.
pub(super) fn file_nodes(inf: &Inference, tables: &DocTables, src: &Src) -> Vec<Node> {
    let ast = inf.ast;
    let mut locals: HashMap<&str, usize> = HashMap::new();
    let mut imports: HashMap<&str, &str> = HashMap::new();
    for (gi, g) in tables.stmt_gaps.iter().enumerate() {
        match &ast.stmts[g.stmt] {
            Stmt::ExportDecl { inner: Some(d), .. } => decl_names(d, &mut |n| {
                locals.insert(n, gi);
            }),
            Stmt::ImportDecl {
                default,
                namespace,
                named,
                source,
                ..
            } => {
                let local = named.iter().map(|(o, a)| a.as_ref().unwrap_or(o));
                for n in default.iter().chain(namespace).chain(local) {
                    imports.insert(n.as_str(), source.as_str());
                }
            }
            s => decl_names(s, &mut |n| {
                locals.insert(n, gi);
            }),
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
            n.from = imports.get(orig.as_str()).map(|s| s.to_string());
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
    out.into_iter().map(|(_, n)| n).collect()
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
                ExportStar::AsNamespace(ns) => {
                    clause_node(src, g, "namespaceReexport", ns, ns.clone())
                }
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

/// The overload signatures of each overloaded top-level function. In
/// TypeScript the signatures are what a caller sees; the implementation
/// after them is not part of the export face.
struct Overloads {
    /// implementation statement -> its signature statements
    by_impl: HashMap<usize, Vec<usize>>,
}

impl Overloads {
    fn of(ast: &Ast, tables: &DocTables, src: &Src) -> Self {
        let mut sigs: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut by_impl = HashMap::new();
        for (gi, g) in tables.stmt_gaps.iter().enumerate() {
            let d = match &ast.stmts[g.stmt] {
                Stmt::ExportDecl { inner: Some(d), .. } => &**d,
                s => s,
            };
            match d {
                Stmt::Block(b) if b.is_empty() => {
                    if let Some(name) = signature_name(src, g) {
                        sigs.entry(name).or_default().push(gi);
                    }
                }
                Stmt::FnDecl { name, .. } => {
                    if let Some(list) = sigs.remove(name.as_str()) {
                        by_impl.insert(gi, list);
                    }
                }
                _ => {}
            }
        }
        Overloads { by_impl }
    }

    fn of_impl(&self, gi: usize) -> Option<&[usize]> {
        self.by_impl.get(&gi).map(Vec::as_slice)
    }
}

/// The function name of a top-level statement that is an overload
/// signature (`[export] function f(…): T;`).
fn signature_name<'a>(src: &Src<'a>, g: &StmtGap) -> Option<&'a str> {
    let (mut k, end) = (src.tok_at(g.start), src.tok_at(g.end));
    if src.t(k) == "export" {
        k += 1;
    }
    k = model::keyword_at(src, k, end);
    if src.t(k) != "function" {
        return None;
    }
    k += 1;
    if src.t(k) == "*" {
        k += 1;
    }
    Some(src.t(k))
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
