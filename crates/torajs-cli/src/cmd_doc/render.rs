//! `tr doc` output: terminal text, or the `--json` document.

use std::fmt::Write;

use super::model::{Member, Node, ParamDoc};

pub(super) struct FileDoc {
    pub path: String,
    /// the package.json `exports` subpath this file answers, if any
    pub subpath: Option<String>,
    pub nodes: Vec<Node>,
}

pub(super) fn text(files: &[FileDoc]) -> String {
    let mut out = String::new();
    for (i, f) in files.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match &f.subpath {
            Some(s) => writeln!(out, "{} ({s})", f.path),
            None => writeln!(out, "{}", f.path),
        }
        .unwrap();
        for n in &f.nodes {
            out.push('\n');
            out.push_str(&n.signature);
            let renamed = n.exported_as.len() != 1 || n.exported_as[0] != n.name;
            // a re-export's signature already spells its names
            if renamed && !matches!(n.kind, "reexport" | "namespaceReexport") {
                write!(out, "  (exported as {})", n.exported_as.join(", ")).unwrap();
            }
            // passed on by an `export *`
            if let (Some(_), Some(from)) = (&n.defined_in, &n.from) {
                write!(out, "  (from \"{from}\")").unwrap();
            }
            out.push('\n');
            indent(&mut out, n.doc.as_deref(), "  ");
            for m in &n.members {
                writeln!(out, "  {}", m.signature).unwrap();
                indent(&mut out, m.doc.as_deref(), "    ");
            }
        }
    }
    out
}

fn indent(out: &mut String, doc: Option<&str>, pad: &str) {
    for line in doc.unwrap_or("").lines() {
        if line.is_empty() {
            out.push('\n');
        } else {
            writeln!(out, "{pad}{line}").unwrap();
        }
    }
}

pub(super) fn json(files: &[FileDoc]) -> String {
    let mut o = String::from("{\"version\":1,\"files\":[");
    for (i, f) in files.iter().enumerate() {
        comma(&mut o, i);
        o.push_str("{\"path\":");
        string(&mut o, &f.path);
        o.push_str(",\"subpath\":");
        opt(&mut o, f.subpath.as_deref());
        o.push_str(",\"nodes\":[");
        for (j, n) in f.nodes.iter().enumerate() {
            comma(&mut o, j);
            node(&mut o, n);
        }
        o.push_str("]}");
    }
    o.push_str("]}\n");
    o
}

fn node(o: &mut String, n: &Node) {
    o.push_str("{\"kind\":");
    string(o, n.kind);
    o.push_str(",\"name\":");
    opt(o, Some(n.name.as_str()).filter(|s| !s.is_empty()));
    o.push_str(",\"exportedAs\":");
    strings(o, &n.exported_as);
    write!(
        o,
        ",\"location\":{{\"line\":{},\"col\":{}}},\"doc\":",
        n.line, n.col
    )
    .unwrap();
    opt(o, n.doc.as_deref());
    o.push_str(",\"signature\":");
    string(o, &n.signature);
    o.push_str(",\"typeParams\":");
    strings(o, &n.type_params);
    o.push_str(",\"params\":[");
    for (i, p) in n.params.iter().enumerate() {
        comma(o, i);
        param(o, p);
    }
    o.push_str("],\"returnType\":");
    opt(o, n.return_type.as_deref());
    o.push_str(",\"type\":");
    opt(o, n.ty.as_deref());
    o.push_str(",\"members\":[");
    for (i, m) in n.members.iter().enumerate() {
        comma(o, i);
        member(o, m);
    }
    o.push_str("],\"from\":");
    opt(o, n.from.as_deref());
    o.push_str(",\"definedIn\":");
    opt(o, n.defined_in.as_deref());
    o.push('}');
}

fn param(o: &mut String, p: &ParamDoc) {
    o.push_str("{\"name\":");
    string(o, &p.name);
    o.push_str(",\"type\":");
    opt(o, p.ty.as_deref());
    write!(
        o,
        ",\"optional\":{},\"rest\":{},\"hasDefault\":{}}}",
        p.optional, p.rest, p.has_default
    )
    .unwrap();
}

fn member(o: &mut String, m: &Member) {
    o.push_str("{\"kind\":");
    string(o, m.kind);
    o.push_str(",\"name\":");
    string(o, &m.name);
    o.push_str(",\"signature\":");
    string(o, &m.signature);
    o.push_str(",\"visibility\":");
    string(o, m.visibility);
    write!(
        o,
        ",\"static\":{},\"abstract\":{},\"optional\":{},\"doc\":",
        m.is_static, m.is_abstract, m.optional
    )
    .unwrap();
    opt(o, m.doc.as_deref());
    o.push('}');
}

fn comma(o: &mut String, i: usize) {
    if i > 0 {
        o.push(',');
    }
}

fn strings(o: &mut String, list: &[String]) {
    o.push('[');
    for (i, s) in list.iter().enumerate() {
        comma(o, i);
        string(o, s);
    }
    o.push(']');
}

fn opt(o: &mut String, s: Option<&str>) {
    match s {
        Some(s) => string(o, s),
        None => o.push_str("null"),
    }
}

fn string(o: &mut String, s: &str) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => write!(o, "\\u{:04x}", c as u32).unwrap(),
            c => o.push(c),
        }
    }
    o.push('"');
}
