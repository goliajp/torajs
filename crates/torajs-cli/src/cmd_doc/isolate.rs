//! The checker's types for `tr doc`, made in a child process. Some
//! legal files make a desugar or the checker panic (a class whose
//! parent is declared after it, a field on a `Map` subclass), and the
//! binary aborts on a panic. The child, `tr doc --checked-nodes <path>`
//! with the file's text on stdin, makes the file's nodes with the
//! checker and writes back what inference fills in; when it does not
//! exit cleanly, the nodes keep what the parsed file alone shows.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use serde_json::{Value, json};

use super::extract;
use super::infer::{Inference, Mode};
use super::model::{Node, ParamDoc};
use super::scan::Src;

/// The argument that makes `tr doc` the child.
pub(super) const FLAG: &str = "--checked-nodes";

/// Gives `nodes`, made from the file at `path` holding `text` without
/// the checker, what the child made of them with it.
pub(super) fn fill(path: &Path, shown: &str, text: &str, nodes: &mut [Node]) {
    let Some(filled) = child_nodes(path, text) else {
        return;
    };
    // both sides make the nodes by the same walk, so a mismatch is a bug:
    // say so instead of printing the file without its inferred types
    if filled.len() != nodes.len() {
        eprintln!(
            "{shown}: inferred types dropped: the checker gave {} nodes, expected {}",
            filled.len(),
            nodes.len()
        );
        return;
    }
    let Some(filled) = filled.iter().map(decode).collect::<Option<Vec<_>>>() else {
        eprintln!("{shown}: inferred types dropped: unreadable checker output");
        return;
    };
    for (n, f) in nodes.iter_mut().zip(filled) {
        n.signature = f.signature;
        n.ty = f.ty;
        n.return_type = f.return_type;
        n.type_params = f.type_params;
        n.params = f.params;
    }
}

/// What the child wrote, when it exited cleanly.
fn child_nodes(path: &Path, text: &str) -> Option<Vec<Value>> {
    let exe = std::env::current_exe().ok()?;
    let mut child = Command::new(exe)
        .arg("doc")
        .arg(FLAG)
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // dropping stdin closes it, which ends the child's read
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut w| w.write_all(text.as_bytes()).is_ok());
    let out = child.wait_with_output().ok()?;
    if !wrote || !out.status.success() {
        return None;
    }
    match serde_json::from_slice(&out.stdout).ok()? {
        Value::Array(list) => Some(list),
        _ => None,
    }
}

/// The child: the nodes of the file at `path`, its text read from
/// stdin, made with the checker, as JSON on stdout.
pub(super) fn serve(path: &str) -> ExitCode {
    let mut text = String::new();
    if std::io::stdin().read_to_string(&mut text).is_err() {
        return ExitCode::from(2);
    }
    let Ok((tokens, ast, tables)) = super::parse_text(Path::new(path), &text) else {
        return ExitCode::from(2);
    };
    let src = Src::new(&text, &tokens, &ast.type_ann_spans);
    let inf = Inference::new(&ast, Mode::Checked);
    let (nodes, _) = extract::file_nodes(&inf, &tables, &src);
    print!("{}", Value::Array(nodes.iter().map(encode).collect()));
    ExitCode::SUCCESS
}

/// The parts of a node inference fills in.
fn encode(n: &Node) -> Value {
    let params: Vec<Value> = n
        .params
        .iter()
        .map(|p| {
            json!({
                "name": p.name,
                "ty": p.ty,
                "optional": p.optional,
                "rest": p.rest,
                "hasDefault": p.has_default,
                "toks": [p.toks.0, p.toks.1, p.toks.2],
            })
        })
        .collect();
    json!({
        "signature": n.signature,
        "ty": n.ty,
        "returnType": n.return_type,
        "typeParams": n.type_params,
        "params": params,
    })
}

/// [`encode`] read back; `None` for anything it does not write.
fn decode(v: &Value) -> Option<Node> {
    let opt = |v: &Value| match v {
        Value::Null => Some(None),
        Value::String(s) => Some(Some(s.clone())),
        _ => None,
    };
    let strs = |v: &Value| -> Option<Vec<String>> {
        v.as_array()?
            .iter()
            .map(|s| s.as_str().map(str::to_string))
            .collect()
    };
    let mut params = Vec::new();
    for p in v.get("params")?.as_array()? {
        let toks = p.get("toks")?.as_array()?;
        let tok = |i: usize| -> Option<usize> { usize::try_from(toks.get(i)?.as_u64()?).ok() };
        params.push(ParamDoc {
            name: p.get("name")?.as_str()?.to_string(),
            ty: opt(p.get("ty")?)?,
            optional: p.get("optional")?.as_bool()?,
            rest: p.get("rest")?.as_bool()?,
            has_default: p.get("hasDefault")?.as_bool()?,
            toks: (tok(0)?, tok(1)?, tok(2)?),
        });
    }
    Some(Node {
        signature: v.get("signature")?.as_str()?.to_string(),
        ty: opt(v.get("ty")?)?,
        return_type: opt(v.get("returnType")?)?,
        type_params: strs(v.get("typeParams")?)?,
        params,
        ..Node::default()
    })
}
