use crate::ast::{
    Ast, Expr, ExprId, JsxAttr, JsxAttrValue, JsxChild, JsxElement, JsxName, Stmt, clean_jsx_text,
    desugar_jsx,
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
fn lowering_refuses_the_forms_it_cannot_place() {
    let mut ast = parse_tsx("const a = 1;\nconst e = <this.R />; /* @jsx h */").unwrap();
    let err = desugar_jsx(&mut ast, 0, 0, "").unwrap_err();
    assert!(err.starts_with("JSX is not supported yet at 23:"), "{err}");
    let mut ast = parse_tsx("const e = <a __proto__={null} />;").unwrap();
    assert!(desugar_jsx(&mut ast, 0, 0, "").is_err());
    let mut ast = parse_tsx("const a = <T,>(o: T) => o;").unwrap();
    assert!(desugar_jsx(&mut ast, 0, 0, "").is_ok());
    assert_eq!(ast.stmts.len(), 1);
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
fn classic_elements_become_factory_calls() {
    let src =
        "/* @jsxRuntime classic @jsx h.c */ const e = <A.B x y=\"s\" {...p}>t{c}<i />{...q}</A.B>;";
    let mut ast = parse_tsx(src).unwrap();
    desugar_jsx(&mut ast, 0, 0, src).unwrap();
    assert!(ast.jsx_at.is_none() && ast.jsx_pragmas.is_empty());
    assert!(!ast.exprs.iter().any(|e| matches!(e, Expr::Jsx(_))));
    assert_eq!(ast.jsx_origins.len(), 2);
    let outer = ast
        .jsx_origins
        .iter()
        .find(|(_, o)| o.name.as_deref() == Some("A.B"))
        .map(|(id, o)| (*id, o.intrinsic))
        .unwrap();
    assert!(!outer.1);
    let Expr::Call { callee, args } = ast.get_expr(outer.0) else {
        panic!("not a call")
    };
    assert!(matches!(ast.get_expr(*callee), Expr::Member { name, .. } if name == "c"));
    assert!(matches!(ast.get_expr(args[0]), Expr::Member { name, .. } if name == "B"));
    let Expr::ObjectLit { fields } = ast.get_expr(args[1]) else {
        panic!("props are not an object")
    };
    let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str().unwrap()).collect();
    assert_eq!(keys, ["x", "y", "__spread__"]);
    assert!(matches!(ast.get_expr(fields[0].1), Expr::Bool(true)));
    assert_eq!(args.len(), 6);
    assert!(matches!(ast.get_expr(args[2]), Expr::String(s) if s.as_bytes() == b"t"));
    assert!(matches!(ast.get_expr(args[3]), Expr::Ident(n) if n == "c"));
    assert!(matches!(ast.get_expr(args[5]), Expr::Spread { .. }));
    let Expr::Call { args: inner, .. } = ast.get_expr(args[4]) else {
        panic!("a nested element is a call")
    };
    assert!(matches!(ast.get_expr(inner[0]), Expr::String(s) if s.as_bytes() == b"i"));
    assert!(matches!(ast.get_expr(inner[1]), Expr::Null));
}

/// The arguments of the call that replaced the element written as
/// `name` (`None` for a fragment), and the callee's name.
fn call_of(ast: &Ast, name: Option<&str>) -> (String, Vec<ExprId>) {
    let id = ast
        .jsx_origins
        .iter()
        .find(|(_, o)| o.name.as_deref() == name)
        .map(|(id, _)| *id)
        .expect("a lowered element");
    let Expr::Call { callee, args } = ast.get_expr(id) else {
        panic!("not a call")
    };
    let Expr::Ident(callee) = ast.get_expr(*callee) else {
        panic!("callee is not a name")
    };
    (callee.clone(), args.clone())
}

fn prop_keys(ast: &Ast, props: ExprId) -> Vec<String> {
    let Expr::ObjectLit { fields } = ast.get_expr(props) else {
        panic!("props are not an object")
    };
    fields
        .iter()
        .map(|(k, _)| k.as_str().unwrap().to_string())
        .collect()
}

fn is_ident(ast: &Ast, e: ExprId, name: &str) -> bool {
    matches!(ast.get_expr(e), Expr::Ident(n) if n == name)
}

#[test]
fn automatic_elements_become_dev_runtime_calls() {
    let src = "/** @jsxImportSource ./rt */ let _jsxDEV = 0;\n\
               const a = <A key=\"k\" x {...p}>t<i /></A>;\n\
               const b = <B {...p} key=\"k\">{c}</B>;\n\
               const f = <>{...q}</>;";
    let mut ast = parse_tsx(src).unwrap();
    desugar_jsx(&mut ast, 0, 0, src).unwrap();
    assert!(!ast.exprs.iter().any(|e| matches!(e, Expr::Jsx(_))));
    let imports: Vec<_> = ast.stmts[..2]
        .iter()
        .map(|s| match s {
            Stmt::ImportDecl { named, source, .. } => (source.as_str(), named.as_slice()),
            s => panic!("not an import: {s:?}"),
        })
        .collect();
    // the file spells `_jsxDEV`, so the binding takes the next name
    let dev = |n: &str, l: &str| (n.to_string(), Some(l.to_string()));
    assert_eq!(imports[0].0, "./rt/jsx-dev-runtime");
    assert_eq!(
        imports[0].1,
        [dev("jsxDEV", "_jsxDEV2"), dev("Fragment", "_Fragment")]
    );
    assert_eq!(imports[1].0, "./rt");
    assert_eq!(imports[1].1, [dev("createElement", "_createElement")]);

    let (callee, args) = call_of(&ast, Some("A"));
    assert_eq!(callee, "_jsxDEV2");
    assert_eq!(args.len(), 6);
    assert_eq!(prop_keys(&ast, args[1]), ["x", "__spread__", "children"]);
    assert!(matches!(ast.get_expr(args[2]), Expr::String(s) if s.as_bytes() == b"k"));
    assert!(matches!(ast.get_expr(args[3]), Expr::Bool(true)));
    // top-level code passes `undefined` as `self`, whatever `this` is there
    assert!(is_ident(&ast, args[4], "undefined") && is_ident(&ast, args[5], "undefined"));

    let (callee, args) = call_of(&ast, Some("B"));
    assert_eq!(callee, "_createElement");
    assert_eq!(prop_keys(&ast, args[1]), ["__spread__", "key"]);
    assert!(args.len() == 3 && is_ident(&ast, args[2], "c"));

    let (callee, args) = call_of(&ast, None);
    assert_eq!(callee, "_jsxDEV2");
    assert!(is_ident(&ast, args[0], "_Fragment"));
    assert!(is_ident(&ast, args[2], "undefined"));
    assert!(matches!(ast.get_expr(args[3]), Expr::Bool(true)));

    // one child is the value itself, and none adds no field
    let src = "const a = <a>{c}</a>; const b = <b />;";
    let mut ast = parse_tsx(src).unwrap();
    desugar_jsx(&mut ast, 0, 0, src).unwrap();
    let (_, args) = call_of(&ast, Some("a"));
    assert_eq!(prop_keys(&ast, args[1]), ["children"]);
    assert!(matches!(ast.get_expr(args[3]), Expr::Bool(false)));
    let (_, args) = call_of(&ast, Some("b"));
    assert!(prop_keys(&ast, args[1]).is_empty());
    let Stmt::ImportDecl { source, named, .. } = &ast.stmts[0] else {
        panic!("no import")
    };
    assert_eq!(source, "react/jsx-dev-runtime");
    assert_eq!(named.len(), 1);
}

#[test]
fn production_elements_become_jsx_and_jsxs_calls() {
    let src = "const a = <a key=\"k\">{c}</a>; const b = <b>{c}{d}</b>; const f = <>{c}</>;";
    let mut ast = parse_tsx(src).unwrap();
    ast.jsx_base.production = true;
    desugar_jsx(&mut ast, 0, 0, src).unwrap();
    let Stmt::ImportDecl { source, named, .. } = &ast.stmts[0] else {
        panic!("no import")
    };
    assert_eq!(source, "react/jsx-runtime");
    let names: Vec<&str> = named.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["jsx", "jsxs", "Fragment"]);
    // a written key is the third argument, and only then is there one
    let (callee, args) = call_of(&ast, Some("a"));
    assert_eq!(callee, "_jsx");
    assert!(args.len() == 3 && matches!(ast.get_expr(args[2]), Expr::String(_)));
    let (callee, args) = call_of(&ast, Some("b"));
    assert_eq!((callee.as_str(), args.len()), ("_jsxs", 2));
    let (callee, args) = call_of(&ast, None);
    assert_eq!((callee.as_str(), args.len()), ("_jsx", 2));
    assert!(is_ident(&ast, args[0], "_Fragment"));
}

#[test]
fn ts_reads_the_same_text_as_before() {
    let src = "const c: any = 1; const s = <string>c; const t = a < b && c > d;";
    let ast = parse_as(src, Dialect::Ts).unwrap();
    assert!(!ast.exprs.iter().any(|e| matches!(e, Expr::Jsx(_))));
    assert!(ast.exprs.iter().any(|e| matches!(e, Expr::As { .. })));
}
