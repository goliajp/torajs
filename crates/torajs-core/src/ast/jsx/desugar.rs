//! JSX under the classic runtime: every element becomes a call of the
//! file's factory, `F(tag, props | null, ...children)`, rewritten in
//! place so the checker and lowering only ever see an ordinary call
//! and type it off the factory's signature. The rules are Babel's and
//! esbuild's classic transform.

use super::{
    Ast, ExprId, JsxAttr, JsxAttrValue, JsxChild, JsxConfig, JsxElement, JsxName, JsxOrigin,
    clean_jsx_text,
};
use crate::ast::{Expr, PropKey};
use crate::lexer::Span;

/// Rewrites every JSX element parsed at or after `from` into its
/// factory call. A file that holds JSX without `@jsxRuntime classic`
/// is refused: the automatic runtime is not lowered yet, and reading
/// the file as classic would call a factory it never asked for.
pub fn desugar_jsx(ast: &mut Ast, from: usize) -> Result<(), String> {
    let pragmas = std::mem::take(&mut ast.jsx_pragmas);
    let Some(at) = ast.jsx_at.take() else {
        return Ok(());
    };
    let cfg = JsxConfig::from_comments(&pragmas);
    if !cfg.classic {
        return Err(format!(
            "JSX is not supported yet at {at}: the element parses, but nothing lowers it"
        ));
    }
    if let Some(why) = unsupported(ast, from, &cfg) {
        return Err(format!("JSX is not supported yet at {at}: {why}"));
    }
    for i in from..ast.exprs.len() {
        if let Expr::Jsx(el) = &ast.exprs[i] {
            let el = (**el).clone();
            let id = ExprId(i as u32);
            let call = element_call(ast, &cfg, &el, ast.expr_spans[i]);
            let origin = JsxOrigin {
                name: el.name.as_ref().map(|n| n.to_string()),
                intrinsic: el.name.as_ref().is_some_and(is_intrinsic),
            };
            ast.exprs[i] = call;
            ast.jsx_origins.insert(id, origin);
        }
    }
    Ok(())
}

/// Forms the rewrite cannot place yet. A `this` built here has not
/// passed the parser's own handling (a generator method's receiver, a
/// static member's class), so it would read the wrong value; and a
/// `__proto__` attribute sets the props' prototype (§B.3.1), which a
/// plain key does not. Both are refused rather than lowered wrong.
fn unsupported(ast: &Ast, from: usize, cfg: &JsxConfig) -> Option<&'static str> {
    if cfg.factory[0] == "this" || cfg.fragment[0] == "this" {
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

fn add(ast: &mut Ast, e: Expr, span: Span) -> ExprId {
    let id = ast.add_expr(e);
    ast.set_expr_span(id, span);
    id
}

/// `a`, or `a.b.c` read member by member; a leading `this` is the
/// `this` value.
fn path_expr(ast: &mut Ast, parts: &[String], span: Span) -> ExprId {
    let head = match parts[0].as_str() {
        "this" => Expr::This,
        n => Expr::Ident(n.to_string()),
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
        Some(n) if is_intrinsic(n) => add(ast, Expr::String(n.to_string().into()), span),
        Some(JsxName::Member(parts)) => path_expr(ast, parts, span),
        Some(n) => add(ast, Expr::Ident(n.to_string()), span),
    };
    let props = props_expr(ast, &el.attrs, span);
    let mut args = vec![tag, props];
    for c in &el.children {
        match c {
            JsxChild::Text(s) => {
                if let Some(text) = clean_jsx_text(&s.value) {
                    args.push(add(ast, Expr::String(text), span));
                }
            }
            JsxChild::Container(None) => {}
            JsxChild::Container(Some(e)) | JsxChild::Element(e) => args.push(*e),
            JsxChild::Spread(e) => match ast.get_expr(*e) {
                // the parser's static-spread fold, for the same reason
                Expr::Array(els) => args.extend(els.clone()),
                _ => args.push(add(ast, Expr::Spread { expr: *e }, span)),
            },
        }
    }
    Expr::Call { callee, args }
}

/// `null` for a tag without attributes, otherwise an object literal
/// in attribute order: a bare attribute is `true`, a string is its
/// decoded value, `{...e}` spreads.
fn props_expr(ast: &mut Ast, attrs: &[JsxAttr], span: Span) -> ExprId {
    if attrs.is_empty() {
        return add(ast, Expr::Null, span);
    }
    let mut fields: Vec<(PropKey, ExprId)> = Vec::with_capacity(attrs.len());
    for a in attrs {
        match a {
            JsxAttr::Spread(e) => fields.push(("__spread__".into(), *e)),
            JsxAttr::Named { ns, name, value } => {
                let key = match ns {
                    Some(ns) => format!("{ns}:{name}"),
                    None => name.clone(),
                };
                let v = match value {
                    None => add(ast, Expr::Bool(true), span),
                    Some(JsxAttrValue::Str(s)) => add(ast, Expr::String(s.value.clone()), span),
                    Some(JsxAttrValue::Container(e) | JsxAttrValue::Element(e)) => *e,
                };
                fields.push((key.into(), v));
            }
        }
    }
    add(ast, Expr::ObjectLit { fields }, span)
}
