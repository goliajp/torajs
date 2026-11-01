//! JSX under the automatic runtime. The development form, which
//! `bun run` and `bun build --compile` both emit by default
//! (TypeScript's `react-jsxdev`), makes an element
//! `jsxDEV(tag, props, key, isStaticChildren, source, self)` with
//! `jsxDEV` and `Fragment` imported from `<source>/jsx-dev-runtime`.
//! The production form (`react-jsx`, bun under `NODE_ENV=production`
//! or `--production`) makes it `jsx(tag, props)` or, with static
//! children, `jsxs(tag, props)`, the key a third argument only when
//! one is written, imported with `Fragment` from
//! `<source>/jsx-runtime`.
//!
//! - props hold every attribute but the key, then the children as
//!   the last field: none adds no field, one child that is not a
//!   spread is the value itself, anything else an array, which is
//!   what `isStaticChildren` reports
//! - a `key` written before every spread is the third argument as
//!   written (the last one wins, earlier ones stay props); one after
//!   a spread cannot be pulled out without changing which value wins,
//!   so that element falls back to the classic
//!   `createElement(tag, props, ...children)`, imported from
//!   `<source>` itself
//! - `source` is `undefined`, as bun passes it
//! - `self` is the `this` of the element's position, as bun passes
//!   it: the receiver inside a method, the parser's reading of a
//!   `this` token where the element opens (so a generator method's
//!   receiver and a static member's class come out as that token
//!   would). An element in the file's own code, outside every
//!   function but an arrow, passes `undefined` as bun does, whatever
//!   that `this` evaluates to there.

use super::desugar::{
    add, attr_value, child_exprs, prop_fields, props_expr, replace_element, tag_expr,
};
use super::{Ast, ExprId, JsxAttr, JsxConfig, JsxElement};
use crate::ast::{Expr, Stmt};
use crate::lexer::Span;
use crate::parser::class_field_early_errors::stmt_walk;

/// The local names the injected imports bind, each minted the first
/// time an element needs it, spelled so the file's own text never
/// holds it.
struct Bindings<'s> {
    source: &'s str,
    dev: Option<String>,
    jsx: Option<String>,
    jsxs: Option<String>,
    fragment: Option<String>,
    create: Option<String>,
}

impl Bindings<'_> {
    fn name(source: &str, slot: &mut Option<String>, base: &str) -> String {
        slot.get_or_insert_with(|| {
            let mut name = format!("_{base}");
            let mut n = 2;
            while source.contains(name.as_str()) {
                name = format!("_{base}{n}");
                n += 1;
            }
            name
        })
        .clone()
    }

    fn dev(&mut self) -> String {
        Self::name(self.source, &mut self.dev, "jsxDEV")
    }

    fn jsx(&mut self, is_static: bool) -> String {
        match is_static {
            true => Self::name(self.source, &mut self.jsxs, "jsxs"),
            false => Self::name(self.source, &mut self.jsx, "jsx"),
        }
    }

    fn fragment(&mut self) -> String {
        Self::name(self.source, &mut self.fragment, "Fragment")
    }

    fn create(&mut self) -> String {
        Self::name(self.source, &mut self.create, "createElement")
    }
}

/// Rewrites every element at or after arena slot `from` and puts the
/// imports the calls need at statement `stmt_at`.
pub(super) fn desugar_automatic(
    ast: &mut Ast,
    cfg: &JsxConfig,
    from: usize,
    stmt_at: usize,
    source: &str,
) {
    let mut top = std::collections::HashSet::new();
    for s in &ast.stmts[stmt_at..] {
        stmt_walk(ast, s, &mut |e| {
            if e.0 as usize >= from && matches!(ast.exprs[e.0 as usize], Expr::Jsx(_)) {
                top.insert(e);
            }
            false
        });
    }
    let mut b = Bindings {
        source,
        dev: None,
        jsx: None,
        jsxs: None,
        fragment: None,
        create: None,
    };
    for i in from..ast.exprs.len() {
        if let Expr::Jsx(el) = &ast.exprs[i] {
            let el = (**el).clone();
            let span = ast.expr_spans[i];
            let call = match key_attr(&el.attrs) {
                Some(key) => {
                    let id = ExprId(i as u32);
                    let top_level = top.contains(&id);
                    runtime_call(ast, cfg, &mut b, &el, key, span, top_level)
                }
                None => create_call(ast, &mut b, &el, span),
            };
            replace_element(ast, i, &el, call);
        }
    }
    let mut imports = Vec::new();
    let named: Vec<(String, Option<String>)> = [
        ("jsxDEV", b.dev),
        ("jsx", b.jsx),
        ("jsxs", b.jsxs),
        ("Fragment", b.fragment),
    ]
    .into_iter()
    .filter_map(|(name, local)| local.map(|l| (name.to_string(), Some(l))))
    .collect();
    if !named.is_empty() {
        let module = match cfg.production {
            true => "jsx-runtime",
            false => "jsx-dev-runtime",
        };
        imports.push(import_decl(
            named,
            format!("{}/{module}", cfg.import_source),
        ));
    }
    if let Some(local) = b.create {
        let named = vec![("createElement".to_string(), Some(local))];
        imports.push(import_decl(named, cfg.import_source.clone()));
    }
    ast.stmts.splice(stmt_at..stmt_at, imports);
}

fn import_decl(named: Vec<(String, Option<String>)>, source: String) -> Stmt {
    Stmt::ImportDecl {
        default: None,
        namespace: None,
        named,
        source,
        type_only: false,
        type_named: Vec::new(),
        deferred: false,
        attributes: Vec::new(),
    }
}

/// Where the element's key is: `Some(None)` without one, `Some(Some(i))`
/// for the key attribute at `i`, and `None` when a key follows a
/// spread and the element takes `createElement`.
fn key_attr(attrs: &[JsxAttr]) -> Option<Option<usize>> {
    let first_spread = attrs.iter().position(|a| matches!(a, JsxAttr::Spread(_)));
    let last_key = attrs
        .iter()
        .rposition(|a| matches!(a, JsxAttr::Named { ns: None, name, .. } if name == "key"));
    match (first_spread, last_key) {
        (Some(s), Some(k)) if k > s => None,
        (_, k) => Some(k),
    }
}

/// The runtime call of an element whose key, if written, comes before
/// every spread.
fn runtime_call(
    ast: &mut Ast,
    cfg: &JsxConfig,
    b: &mut Bindings,
    el: &JsxElement,
    key: Option<usize>,
    span: Span,
    top_level: bool,
) -> Expr {
    let tag = match &el.name {
        None => add(ast, Expr::Ident(b.fragment()), span),
        Some(n) => tag_expr(ast, n, span),
    };
    let attrs: Vec<&JsxAttr> = (el.attrs.iter().enumerate())
        .filter(|(j, _)| Some(*j) != key)
        .map(|(_, a)| a)
        .collect();
    let mut fields = prop_fields(ast, &attrs, span);
    let (kids, spread) = child_exprs(ast, &el.children, span);
    let is_static = spread || kids.len() > 1;
    if is_static {
        let arr = add(ast, Expr::Array(kids), span);
        fields.push(("children".into(), arr));
    } else if let Some(&kid) = kids.first() {
        fields.push(("children".into(), kid));
    }
    let props = add(ast, Expr::ObjectLit { fields }, span);
    let key = match key.map(|k| &el.attrs[k]) {
        Some(JsxAttr::Named { value, .. }) => Some(attr_value(ast, value.as_ref(), span)),
        _ => None,
    };
    if cfg.production {
        let callee = add(ast, Expr::Ident(b.jsx(is_static)), span);
        let mut args = vec![tag, props];
        args.extend(key);
        return Expr::Call { callee, args };
    }
    let callee = add(ast, Expr::Ident(b.dev()), span);
    let key = key.unwrap_or_else(|| undefined(ast, span));
    let is_static = add(ast, Expr::Bool(is_static), span);
    let source = undefined(ast, span);
    let this = if top_level {
        undefined(ast, span)
    } else {
        el.this
    };
    Expr::Call {
        callee,
        args: vec![tag, props, key, is_static, source, this],
    }
}

/// The classic call a key after a spread falls back to.
fn create_call(ast: &mut Ast, b: &mut Bindings, el: &JsxElement, span: Span) -> Expr {
    let callee = add(ast, Expr::Ident(b.create()), span);
    let tag = match &el.name {
        None => add(ast, Expr::Ident(b.fragment()), span),
        Some(n) => tag_expr(ast, n, span),
    };
    let props = props_expr(ast, &el.attrs, span);
    let mut args = vec![tag, props];
    args.extend(child_exprs(ast, &el.children, span).0);
    Expr::Call { callee, args }
}

fn undefined(ast: &mut Ast, span: Span) -> ExprId {
    add(ast, Expr::Ident("undefined".into()), span)
}
