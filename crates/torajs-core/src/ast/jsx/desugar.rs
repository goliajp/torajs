//! JSX lowering: every element becomes an ordinary call, rewritten in
//! place so the checker and lowering only ever see a call and type it
//! off the callee's signature. Under the classic runtime the call is
//! the file's factory, `F(tag, props | null, ...children)`, by Babel's
//! and esbuild's classic transform; the automatic runtime is in
//! [`super::automatic`].

use super::automatic::desugar_automatic;
use super::{
    Ast, ExprId, JsxAttr, JsxAttrValue, JsxChild, JsxConfig, JsxElement, JsxName, JsxOrigin,
    clean_jsx_text,
};
use crate::ast::{Expr, PropKey};
use crate::lexer::Span;

/// Rewrites every JSX element parsed at or after `from` into its
/// runtime call. The automatic runtime's imports go in at statement
/// `stmt_at`, the first statement of the file the elements came
/// from; `source` is that file's text, which the imported bindings'
/// names are kept out of.
pub fn desugar_jsx(ast: &mut Ast, from: usize, stmt_at: usize, source: &str) -> Result<(), String> {
    let pragmas = std::mem::take(&mut ast.jsx_pragmas);
    let Some(at) = ast.jsx_at.take() else {
        return Ok(());
    };
    let cfg = JsxConfig::from_comments(&ast.jsx_base, &pragmas);
    if let Some(why) = unsupported(ast, from, &cfg) {
        return Err(format!("JSX is not supported yet at {at}: {why}"));
    }
    if !cfg.classic() {
        desugar_automatic(ast, &cfg, from, stmt_at, source);
        return Ok(());
    }
    for i in from..ast.exprs.len() {
        if let Expr::Jsx(el) = &ast.exprs[i] {
            let el = (**el).clone();
            let call = element_call(ast, &cfg, &el, ast.expr_spans[i]);
            replace_element(ast, i, &el, call);
        }
    }
    Ok(())
}

/// Puts `call` where the element at arena slot `i` was, remembering
/// what the element was written as.
pub(super) fn replace_element(ast: &mut Ast, i: usize, el: &JsxElement, call: Expr) {
    let origin = JsxOrigin {
        name: el.name.as_ref().map(|n| n.to_string()),
        intrinsic: el.name.as_ref().is_some_and(is_intrinsic),
    };
    ast.exprs[i] = call;
    ast.jsx_origins.insert(ExprId(i as u32), origin);
}

/// Forms the rewrite cannot place yet. A `this` built here has not
/// passed the parser's own handling (a generator method's receiver, a
/// static member's class), so it would read the wrong value; and a
/// `__proto__` attribute sets the props' prototype (§B.3.1), which a
/// plain key does not. Both are refused rather than lowered wrong.
fn unsupported(ast: &Ast, from: usize, cfg: &JsxConfig) -> Option<&'static str> {
    if cfg.classic() && (cfg.factory[0] == "this" || cfg.fragment[0] == "this") {
        return Some("a factory read off `this` is not lowered");
    }
    for e in &ast.exprs[from..] {
        let Expr::Jsx(el) = e else { continue };
        if matches!(&el.name, Some(JsxName::Member(p)) if p[0] == "this") {
            return Some("a member tag read off `this` is not lowered");
        }
        let proto =
            |a: &JsxAttr| matches!(a, JsxAttr::Named { ns: None, name, .. } if name == "__proto__");
        if el.attrs.iter().any(proto) {
            return Some("a `__proto__` attribute is not lowered");
        }
    }
    None
}

/// A lowercase name, or one holding `-` or a namespace, is an
/// intrinsic element and passes as a string.
fn is_intrinsic(name: &JsxName) -> bool {
    match name {
        JsxName::Ident(s) => s.starts_with(|c: char| c.is_ascii_lowercase()) || s.contains('-'),
        JsxName::Namespaced { .. } => true,
        JsxName::Member(_) => false,
    }
}

pub(super) fn add(ast: &mut Ast, e: Expr, span: Span) -> ExprId {
    let id = ast.add_expr(e);
    ast.set_expr_span(id, span);
    id
}

/// `a`, or `a.b.c` read member by member; a leading `this` is the
/// `this` value.
fn path_expr(ast: &mut Ast, parts: &[String], span: Span) -> ExprId {
    let head = match parts[0].as_str() {
        "this" => Expr::This,
        // a pragma comment can name it, which no token stream carries
        n => {
            ast.census.note(n);
            Expr::Ident(n.to_string())
        }
    };
    let mut e = add(ast, head, span);
    for p in &parts[1..] {
        e = add(
            ast,
            Expr::Member {
                obj: e,
                name: p.clone(),
            },
            span,
        );
    }
    e
}

fn element_call(ast: &mut Ast, cfg: &JsxConfig, el: &JsxElement, span: Span) -> Expr {
    let callee = path_expr(ast, &cfg.factory, span);
    let tag = match &el.name {
        None => path_expr(ast, &cfg.fragment, span),
        Some(n) => tag_expr(ast, n, span),
    };
    let props = props_expr(ast, &el.attrs, span);
    let mut args = vec![tag, props];
    args.extend(child_exprs(ast, &el.children, span).0);
    Expr::Call { callee, args }
}

/// An intrinsic element's name as a string, otherwise the value the
/// name reads.
pub(super) fn tag_expr(ast: &mut Ast, name: &JsxName, span: Span) -> ExprId {
    match name {
        n if is_intrinsic(n) => add(ast, Expr::String(n.to_string().into()), span),
        JsxName::Member(parts) => path_expr(ast, parts, span),
        n => {
            let n = n.to_string();
            ast.census.note(&n);
            add(ast, Expr::Ident(n), span)
        }
    }
}

/// The children as a list of values: folded text, each container's
/// and nested element's expression, and a `{...e}` as a spread
/// element. The flag says whether any child was a spread.
pub(super) fn child_exprs(ast: &mut Ast, children: &[JsxChild], span: Span) -> (Vec<ExprId>, bool) {
    let mut out = Vec::new();
    let mut spread = false;
    for c in children {
        match c {
            JsxChild::Text(s) => {
                if let Some(text) = clean_jsx_text(&s.value) {
                    out.push(add(ast, Expr::String(text), span));
                }
            }
            JsxChild::Container(None) => {}
            JsxChild::Container(Some(e)) | JsxChild::Element(e) => out.push(*e),
            JsxChild::Spread(e) => {
                spread = true;
                match ast.get_expr(*e) {
                    // the parser's static-spread fold, for the same reason
                    Expr::Array(els) => out.extend(els.clone()),
                    _ => out.push(add(ast, Expr::Spread { expr: *e }, span)),
                }
            }
        }
    }
    (out, spread)
}

/// `null` for a tag without attributes, otherwise the object literal
/// of [`prop_fields`].
pub(super) fn props_expr(ast: &mut Ast, attrs: &[JsxAttr], span: Span) -> ExprId {
    if attrs.is_empty() {
        return add(ast, Expr::Null, span);
    }
    let attrs: Vec<&JsxAttr> = attrs.iter().collect();
    let fields = prop_fields(ast, &attrs, span);
    add(ast, Expr::ObjectLit { fields }, span)
}

/// The attributes as object-literal fields, in attribute order: a
/// bare attribute is `true`, a string is its decoded value, `{...e}`
/// spreads.
pub(super) fn prop_fields(ast: &mut Ast, attrs: &[&JsxAttr], span: Span) -> Vec<(PropKey, ExprId)> {
    let mut fields: Vec<(PropKey, ExprId)> = Vec::with_capacity(attrs.len());
    for a in attrs {
        match a {
            JsxAttr::Spread(e) => fields.push(("__spread__".into(), *e)),
            JsxAttr::Named { ns, name, value } => {
                let key = match ns {
                    Some(ns) => format!("{ns}:{name}"),
                    None => name.clone(),
                };
                let v = attr_value(ast, value.as_ref(), span);
                fields.push((key.into(), v));
            }
        }
    }
    fields
}

/// A bare attribute is `true`, a string its decoded value.
pub(super) fn attr_value(ast: &mut Ast, value: Option<&JsxAttrValue>, span: Span) -> ExprId {
    match value {
        None => add(ast, Expr::Bool(true), span),
        Some(JsxAttrValue::Str(s)) => add(ast, Expr::String(s.value.clone()), span),
        Some(JsxAttrValue::Container(e) | JsxAttrValue::Element(e)) => *e,
    }
}
