use crate::ast::{
    Ast, Expr, ExprId, JsxAttr, JsxAttrValue, JsxChild, JsxElement, JsxName, clean_jsx_text,
    reject_jsx,
};
use crate::parser::Dialect;

fn parse_as(src: &str, dialect: Dialect) -> Result<Ast, String> {
    let tokens = crate::lexer::tokenize_as(src, false, dialect).map_err(|e| format!("lex: {e}"))?;
    crate::parser::parse_program(src, &tokens, false, dialect)
}

fn parse_tsx(src: &str) -> Result<Ast, String> {
    parse_as(src, Dialect::Tsx)
}

/// The outermost element: children are added to the arena first.
fn root(ast: &Ast) -> &JsxElement {
    ast.exprs
        .iter()
        .rev()
        .find_map(|e| match e {
            Expr::Jsx(el) => Some(&**el),
            _ => None,
        })
        .expect("a JSX element")
}

fn el(ast: &Ast, id: ExprId) -> &JsxElement {
    match ast.get_expr(id) {
        Expr::Jsx(el) => el,
        e => panic!("not an element: {e:?}"),
    }
}

fn text(c: &JsxChild) -> String {
    match c {
        JsxChild::Text(s) => s.value.to_string_lossy_owned(),
        c => panic!("not text: {c:?}"),
    }
}

#[test]
fn element_names() {
    let ast = parse_tsx("const e = <div />;").unwrap();
    let r = root(&ast);
    assert_eq!(r.name, Some(JsxName::Ident("div".into())));
    assert!(r.self_closing && r.attrs.is_empty() && r.children.is_empty());

    let ast = parse_tsx("const e = <svg:rect></svg:rect>;").unwrap();
    let ns = JsxName::Namespaced {
        ns: "svg".into(),
        name: "rect".into(),
    };
    assert_eq!(root(&ast).name, Some(ns));
    assert!(!root(&ast).self_closing);

    let ast = parse_tsx("const e = <a.b.c>x</a.b.c>;").unwrap();
    let m = JsxName::Member(vec!["a".into(), "b".into(), "c".into()]);
    assert_eq!(root(&ast).name, Some(m));

    let ast = parse_tsx("const e = <my-elem data-x='1' />;").unwrap();
    assert_eq!(root(&ast).name, Some(JsxName::Ident("my-elem".into())));
}

#[test]
fn attributes() {
    let src = r#"const e = <input disabled x="1" y={1 + 2} {...p} xlink:href='u' />;"#;
    let ast = parse_tsx(src).unwrap();
    let a = &root(&ast).attrs;
    assert_eq!(a.len(), 5);
    assert!(matches!(&a[0], JsxAttr::Named { ns: None, name, value: None } if name == "disabled"));
    match &a[1] {
        JsxAttr::Named {
            name,
            value: Some(JsxAttrValue::Str(s)),
            ..
        } => assert_eq!((name.as_str(), s.raw.as_str()), ("x", "1")),
        a => panic!("{a:?}"),
    }
    match &a[2] {
        JsxAttr::Named {
            value: Some(JsxAttrValue::Container(e)),
            ..
        } => assert!(matches!(ast.get_expr(*e), Expr::BinOp { .. })),
        a => panic!("{a:?}"),
    }
    match &a[3] {
        JsxAttr::Spread(e) => assert!(matches!(ast.get_expr(*e), Expr::Ident(n) if n == "p")),
        a => panic!("{a:?}"),
    }
    match &a[4] {
        JsxAttr::Named {
            ns: Some(ns),
            name,
            value: Some(JsxAttrValue::Str(s)),
        } => assert_eq!(
            (ns.as_str(), name.as_str(), s.raw.as_str()),
            ("xlink", "href", "u")
        ),
        a => panic!("{a:?}"),
    }
}

#[test]
fn children_and_fragments() {
    let src = "const e = <ul>a{x}{}{/* c */}{...xs}<li>b</li><></></ul>;";
    let ast = parse_tsx(src).unwrap();
    let c = &root(&ast).children;
    assert_eq!(c.len(), 7, "{c:?}");
    assert_eq!(text(&c[0]), "a");
    assert!(
        matches!(&c[1], JsxChild::Container(Some(e)) if matches!(ast.get_expr(*e), Expr::Ident(n) if n == "x"))
    );
    assert!(matches!(&c[2], JsxChild::Container(None)));
    assert!(matches!(&c[3], JsxChild::Container(None)));
    assert!(matches!(&c[4], JsxChild::Spread(_)));
    let JsxChild::Element(li) = &c[5] else {
        panic!("{:?}", c[5])
    };
    assert_eq!(text(&el(&ast, *li).children[0]), "b");
    let JsxChild::Element(frag) = &c[6] else {
        panic!("{:?}", c[6])
    };
    let frag = el(&ast, *frag);
    assert!(frag.name.is_none() && frag.children.is_empty());

    let ast = parse_tsx("const e = <>one<b /></>;").unwrap();
    assert!(root(&ast).name.is_none());
    assert_eq!(root(&ast).children.len(), 2);
}

#[test]
fn an_element_is_a_primary_expression() {
    let ast = parse_tsx("const n = <a />.props; const m = <a>x</a> / 2;").unwrap();
    assert!(ast.exprs.iter().any(
        |e| matches!(e, Expr::Member { obj, name } if name == "props" && matches!(ast.get_expr(*obj), Expr::Jsx(_)))
    ));
    assert!(ast.exprs.iter().any(|e| matches!(e, Expr::BinOp { .. })));
    // a generic arrow is still spelled apart
    let ast = parse_tsx("const k = <T,>(o: T) => o;").unwrap();
    assert!(!ast.exprs.iter().any(|e| matches!(e, Expr::Jsx(_))));
}

#[test]
fn references_decode_in_text_and_strings() {
    let src = "const e = <p title=\"a&amp;b &#x41;\">&lt;&#123;&#x7D;&bogus;&amp</p>;";
    let ast = parse_tsx(src).unwrap();
    let r = root(&ast);
    match &r.attrs[0] {
        JsxAttr::Named {
            value: Some(JsxAttrValue::Str(s)),
            ..
        } => {
            assert_eq!(s.value.to_string_lossy_owned(), "a&b A");
            assert_eq!(s.raw, "a&amp;b &#x41;");
        }
        a => panic!("{a:?}"),
    }
    assert_eq!(text(&r.children[0]), "<{}&bogus;&amp");
}

#[test]
fn child_text_collapses_like_react() {
    let src = "const e = <div>\n    hello\n    world\n  <b />\n  </div>;";
    let ast = parse_tsx(src).unwrap();
    let r = root(&ast);
    let cleaned: Vec<Option<String>> = r
        .children
        .iter()
        .filter_map(|c| match c {
            JsxChild::Text(s) => Some(clean_jsx_text(&s.value).map(|w| w.to_string_lossy_owned())),
            _ => None,
        })
        .collect();
    assert_eq!(cleaned, vec![Some("hello world".into()), None]);
}

#[test]
fn malformed_elements_are_refused() {
    for (src, want) in [
        ("const e = <a></b>;", "expected the closing tag"),
        ("const e = <a.b></a>;", "expected the closing tag"),
        ("const e = <a>x</>;", "expected the closing tag"),
        ("const e = <>x</a>;", "expected `</>`"),
        ("const e = <a>1 > 0</a>;", "unexpected `>` in JSX text"),
        ("const e = <a>}</a>;", "unexpected `}` in JSX text"),
        ("const e = <a x={} />;", "must be a non-empty expression"),
        ("const e = <a {p} />;", "expected `...`"),
        ("const e = <a>{1 2}</a>;", "expected `}`"),
        ("const e = <a>x", "unterminated JSX contents"),
    ] {
        let err = parse_tsx(src).unwrap_err();
        assert!(err.contains(want), "{src}: {err}");
    }
}

#[test]
fn lowering_refuses_the_tree_at_the_element() {
    let ast = parse_tsx("const a = 1;\nconst e = <br />;").unwrap();
    let err = reject_jsx(&ast).unwrap_err();
    assert!(err.starts_with("JSX is not supported yet at 23:"), "{err}");
    let ast = parse_tsx("const a = <T,>(o: T) => o;").unwrap();
    assert!(reject_jsx(&ast).is_ok());
}

#[test]
fn pragmas_come_from_comments_only() {
    let src = "#!/usr/bin/env tr\n// @jsxRuntime classic\nconst s = \"/* @jsx no */\";\n\
               const e = <a /* @jsx h */ />; /** @jsxFrag F */";
    let ast = parse_tsx(src).unwrap();
    assert_eq!(
        ast.jsx_pragmas,
        [" @jsxRuntime classic", " @jsx h ", "* @jsxFrag F "]
    );
    assert!(
        parse_as("// @jsx h", Dialect::Ts)
            .unwrap()
            .jsx_pragmas
            .is_empty()
    );
}

#[test]
fn ts_reads_the_same_text_as_before() {
    let src = "const c: any = 1; const s = <string>c; const t = a < b && c > d;";
    let ast = parse_as(src, Dialect::Ts).unwrap();
    assert!(!ast.exprs.iter().any(|e| matches!(e, Expr::Jsx(_))));
    assert!(ast.exprs.iter().any(|e| matches!(e, Expr::As { .. })));
}
