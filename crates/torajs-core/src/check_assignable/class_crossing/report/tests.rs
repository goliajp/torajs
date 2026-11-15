use super::super::{NOTES, begin_round};
use super::{force, lines, opens, snippet};

#[test]
fn only_the_literal_one_opens_the_switch() {
    assert!(opens(Some("1")));
    for v in [
        None,
        Some("0"),
        Some("true"),
        Some(""),
        Some("1 "),
        Some("yes"),
    ] {
        assert!(!opens(v), "{v:?} must read as closed");
    }
}

/// The report lines of checking `src` with the switch at `on`.
fn report(src: &str, on: bool) -> Vec<String> {
    force(on);
    begin_round();
    let tokens = crate::lexer::tokenize(src).expect("lex");
    let mut ast = crate::parser::parse(src, &tokens).expect("parse");
    ast.source = src.to_string();
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    let r = crate::check::check(&ast);
    assert!(r.is_ok(), "{src}: {r:?}");
    let out = NOTES.with(|n| lines(&ast, &n.borrow()));
    force(false);
    out
}

const MKH: &str = "function mkh(): { b: any } { return { b: JSON.parse(\"1\") }; }\n";

#[test]
fn a_struct_note_names_its_kind_and_the_value_that_noted_it() {
    let src = format!("{MKH}const q: {{ b: {{ k: number }} }} = mkh();\n");
    let out = report(&src, true);
    // the call has a span; the literal `mkh` returns has none, and is
    // named by its id and its node
    for head in ["struct [b] Fields{b}", "struct [k] All"] {
        let at_call = format!("torajs-crossing {head} at 2:33 e#");
        assert!(
            (out.iter()).any(|l| l.starts_with(&at_call) && l.ends_with(" `mkh()`")),
            "{out:#?}"
        );
        let at_lit = format!("torajs-crossing {head} at e#");
        assert!(
            (out.iter()).any(|l| l.starts_with(&at_lit) && l.contains("{ObjectLit")),
            "{out:#?}"
        );
    }
    assert_eq!(
        out.last().map(String::as_str),
        Some("torajs-crossing-summary structs=2 classes=0")
    );
}

#[test]
fn a_class_crossing_is_listed_with_its_site() {
    let src = "class N { x = 1; m(): number { return 1; } }\n\
               class P { x = 2; m(): number { return 2; } }\n\
               const n: N = new P();\n";
    let out = report(src, true);
    let line = (out.iter()).find(|l| l.starts_with("torajs-crossing class N <- P at e#"));
    assert!(line.is_some(), "{out:#?}");
    assert_eq!(
        out.last().map(String::as_str),
        Some("torajs-crossing-summary structs=0 classes=1")
    );
}

#[test]
fn an_empty_round_prints_the_summary_alone() {
    let out = report("const a: number = 1;\nconsole.log(a);\n", true);
    assert_eq!(out, ["torajs-crossing-summary structs=0 classes=0"]);
}

#[test]
fn with_the_switch_off_no_site_is_kept() {
    let src = format!("{MKH}const q: {{ b: {{ k: number }} }} = mkh();\n");
    let out = report(&src, false);
    assert!(NOTES.with(|n| n.borrow().sites.is_empty()));
    assert!(NOTES.with(|n| !n.borrow().structs.is_empty()));
    let unsited = |l: &String| l.ends_with(" at ?") || l.contains("summary");
    assert!(out.iter().all(unsited), "{out:#?}");
}

#[test]
fn an_unspanned_site_is_placed_in_the_nearest_spanned_one() {
    let src = format!("{MKH}const q = mkh();\n");
    let tokens = crate::lexer::tokenize(&src).expect("lex");
    let mut ast = crate::parser::parse(&src, &tokens).expect("parse");
    ast.source = src.clone();
    let has = |i: &u32| ast.expr_spans[*i as usize].end > ast.expr_spans[*i as usize].start;
    let ids = 0..ast.expr_spans.len() as u32;
    let near = ids
        .clone()
        .filter(has)
        .last()
        .expect("a spanned expression");
    let bare = ids
        .filter(|i| !has(i))
        .next()
        .expect("an unspanned expression");
    let text = super::site_text(&ast, Some((bare, Some(near))));
    let want = format!("e#{bare} {{");
    assert!(text.starts_with(&want), "{text}");
    assert!(
        text.contains(&format!("}} in 2:11 e#{near} `mkh()`")),
        "{text}"
    );
    assert_eq!(super::site_text(&ast, None), "?");
}

#[test]
fn a_snippet_is_one_line_and_cut_at_sixty_characters() {
    assert_eq!(snippet("f(\n  a,\n  b)"), "f( a, b)");
    let long = "x".repeat(70);
    assert_eq!(snippet(&long), format!("{}...", "x".repeat(60)));
    assert_eq!(snippet(&"é".repeat(61)), format!("{}...", "é".repeat(60)));
}
