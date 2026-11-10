use super::*;
use crate::{lexer, parser};

fn labels_of(src: &str) -> Labels {
    let tokens = lexer::tokenize(src).expect("lexes");
    let ast: Ast = parser::parse(src, &tokens).expect("parses");
    labels(&ast, "TextDecoder", false)
}

#[test]
fn utf8_labels_and_rejected_ones_keep_the_utf8_class() {
    let src = r#"
new TextDecoder();
new TextDecoder("UTF8", { fatal: true });
new TextDecoder(" unicode-1-1-utf-8 ");
new TextDecoder("foo");
new TextDecoder("gbk");
new TextDecoder("replacement");
"#;
    assert_eq!(labels_of(src), Labels::Utf8);
    assert_eq!(labels_of("console.log(1);\n"), Labels::Utf8);
}

#[test]
fn literal_labels_name_their_encodings() {
    let src = r#"
new TextDecoder("latin1");
new TextDecoder("\tUTF-16");
new TextDecoder("latin1");
new TextDecoder("utf-8");
new TextDecoder("csiso2022kr");
"#;
    let want = vec![
        ("latin1".to_string(), Encoding::Windows1252),
        ("\tUTF-16".to_string(), Encoding::Utf16le),
        ("utf-8".to_string(), Encoding::Utf8),
    ];
    assert_eq!(labels_of(src), Labels::Literal(want));
}

#[test]
fn anything_else_reads_the_label_at_run_time() {
    for src in [
        "const l: string = \"latin1\";\nnew TextDecoder(l);\n",
        "const T = TextDecoder;\nnew T(\"latin1\");\n",
        "class D extends TextDecoder {}\nnew D();\n",
        "console.log(globalThis.TextDecoder);\n",
        "const g: any = globalThis;\nconsole.log(g);\n",
        "const k = \"TextDecoder\";\nconsole.log(k);\n",
        "const a: any[] = [\"latin1\"];\nnew TextDecoder(...a);\n",
    ] {
        assert_eq!(labels_of(src), Labels::Runtime, "{src}");
    }
    // a read of another global through the global object is no use of it
    assert_eq!(
        labels_of("console.log(globalThis.Math);\nnew TextDecoder();\n"),
        Labels::Utf8
    );
}

#[test]
fn the_rejected_ordinals_are_one_range() {
    let (lo, hi) = rejected_kinds();
    for e in Encoding::ALL {
        assert_eq!(accepted(e), !(lo..=hi).contains(&(e as u8)), "{e:?}");
    }
}

#[test]
fn each_body_names_only_its_kernels() {
    let lit = body(&Labels::Literal(vec![(
        "latin1".into(),
        Encoding::Windows1252,
    )]));
    assert!(lit.contains("label === \"latin1\" ? 21 : "));
    assert!(lit.contains("__torajs_text_decode_windows_1252(input"));
    assert!(!lit.contains("__torajs_text_label_index"));
    let rt = body(&Labels::Runtime);
    assert!(rt.contains("__torajs_text_label_index(label)"));
    assert!(rt.contains("__torajs_text_decode_kind(input"));
    assert!(!rt.contains("__torajs_text_decode_windows_1252"));
    assert!(matches!(body(&Labels::Utf8), Cow::Borrowed(UTF8)));
}

#[test]
fn literals_are_quoted() {
    assert_eq!(quoted("\t a\"\\\n\x0C\r"), r#""\t a\"\\\n\f\r""#);
}
