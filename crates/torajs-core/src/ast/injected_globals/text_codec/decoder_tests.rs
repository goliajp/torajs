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
new TextDecoder("x-sjis");
new TextDecoder("GBK");
"#;
    let want = vec![
        ("latin1".to_string(), Encoding::Windows1252),
        ("\tUTF-16".to_string(), Encoding::Utf16le),
        ("utf-8".to_string(), Encoding::Utf8),
        ("x-sjis".to_string(), Encoding::ShiftJis),
        ("GBK".to_string(), Encoding::Gbk),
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

/// `src` with a literal-label construction in front, so only the form
/// under test can move it off the literal class.
fn labels_with_literal(src: &str) -> Labels {
    labels_of(&format!("const d = new TextDecoder(\"latin1\");\n{src}"))
}

#[test]
fn an_instance_constructor_or_prototype_hands_out_the_class() {
    for src in [
        "new d.constructor(process.argv[2]);\n",
        "new d?.constructor(process.argv[2]);\n",
        "const c: any = (d as any)[\"constructor\"];\nnew c(process.argv[2]);\n",
        "const { constructor: c } = d as any;\nnew c(process.argv[2]);\n",
    ] {
        assert_eq!(labels_with_literal(src), Labels::Runtime, "{src}");
    }
}

#[test]
fn a_proto_read_hands_out_the_class() {
    for src in [
        "new (d as any).__proto__.constructor(process.argv[2]);\n",
        "const p: any = (d as any)[\"__proto__\"];\nconsole.log(p);\n",
    ] {
        assert_eq!(labels_with_literal(src), Labels::Runtime, "{src}");
    }
}

#[test]
fn get_prototype_of_hands_out_the_class() {
    for src in [
        "const p: any = Object.getPrototypeOf(d);\nconsole.log(p);\n",
        "const p: any = Reflect.getPrototypeOf(d);\nconsole.log(p);\n",
        "const { getPrototypeOf } = Object;\nconsole.log(getPrototypeOf(d));\n",
    ] {
        assert_eq!(labels_with_literal(src), Labels::Runtime, "{src}");
    }
}

#[test]
fn code_from_a_string_hands_out_the_global_object() {
    for src in [
        "const g: any = Function(\"return this\")();\nconsole.log(g);\n",
        "const g: any = (0, eval)(\"this\");\nconsole.log(g);\n",
    ] {
        assert_eq!(labels_with_literal(src), Labels::Runtime, "{src}");
    }
}

#[test]
fn a_sloppy_this_is_the_global_object() {
    let src = "const d = new TextDecoder(\"latin1\");\nconst g: any = this;\nconsole.log(g);\n";
    let tokens = lexer::tokenize_as(src, true, crate::dialect::Dialect::Ts).expect("lexes");
    let mut ast: Ast =
        parser::parse_program(src, &tokens, true, crate::dialect::Dialect::Ts).expect("parses");
    ast.sloppy_script_goal = true;
    assert_eq!(labels(&ast, "TextDecoder", false), Labels::Runtime);
    // under the module goal the top-level `this` is a fresh object
    let lit = vec![("latin1".to_string(), Encoding::Windows1252)];
    assert_eq!(labels_of(src), Labels::Literal(lit));
}

#[test]
fn the_global_objects_own_property_hands_it_out() {
    let src = "const g: any = globalThis.globalThis;\nconsole.log(g);\n";
    assert_eq!(labels_with_literal(src), Labels::Runtime);
}

#[test]
fn the_constructor_rejects_the_replacement_encoding_alone() {
    for e in Encoding::ALL {
        assert_eq!(accepted(e), e != Encoding::Replacement, "{e:?}");
    }
    let rt = body(&Labels::Runtime);
    assert!(rt.contains("if (k < 0 || k === 36) {"));
}

#[test]
fn each_body_names_only_its_kernels() {
    let lit = body(&Labels::Literal(vec![(
        "latin1".into(),
        Encoding::Windows1252,
    )]));
    assert!(lit.contains("label === \"latin1\" ? 21 : "));
    assert!(lit.contains("__torajs_text_decode_windows_1252(input"));
    let sjis = body(&Labels::Literal(vec![("sjis".into(), Encoding::ShiftJis)]));
    assert!(sjis.contains("__torajs_text_decode_shift_jis(input"));
    assert!(sjis.contains("k === 34 ? \"shift_jis\" : "));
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

/// The constructor head every class had before a run-time label was
/// converted ahead of the options.
const OLD_CTOR_HEAD: &str = r#"  constructor(label: string = "utf-8", options?: any) {
    if (options != null && typeof options !== "object" && typeof options !== "function") {
      throw new TypeError("The \"options\" argument must be of type object.");
    }
    this.#fatal = options != null && options.fatal ? true : false;
    this.#ignoreBOM = options != null && options.ignoreBOM ? true : false;
"#;

/// A class body assembled around [`OLD_CTOR_HEAD`].
fn old_body(fields: &str, ctor: &str, decode: &str) -> String {
    [
        fields!(),
        fields,
        OLD_CTOR_HEAD,
        ctor,
        "  }\n",
        decode_head!(),
        decode,
        "  }\n",
        tail!(),
    ]
    .concat()
}

#[test]
fn only_a_run_time_label_converts_before_the_options() {
    let utf8 = old_body(
        "  #state: any = new Uint8Array(6);\n",
        concat!(
            "    if (!__torajs_text_label_is_utf8(label)) {\n      ",
            reject!(),
            "\n    }\n"
        ),
        "    return __torajs_text_decode(input, this.#state, flags);\n",
    );
    assert_eq!(body(&Labels::Utf8), utf8);
    let found = vec![
        ("latin1".to_string(), Encoding::Windows1252),
        ("sjis".to_string(), Encoding::ShiftJis),
    ];
    let p = literal(&found);
    let want = old_body(p.fields, &p.ctor, &p.decode);
    assert_eq!(body(&Labels::Literal(found)), want);
    let rt = body(&Labels::Runtime);
    let head = concat!(ctor_sig!(), "    label = `${label}`;\n", ctor_opts!());
    assert!(rt.contains(head));
    assert!(!want.contains("`${label}`"));
}

#[test]
fn a_stream_head_is_the_decoder_head_with_its_dispatch_as_dec() {
    let found = vec![("sjis".to_string(), Encoding::ShiftJis)];
    for labels in [Labels::Utf8, Labels::Literal(found), Labels::Runtime] {
        let head = stream_head(&labels, "  #t: any;\n");
        let p = parts(&labels);
        let want = [
            fields!(),
            p.fields,
            "  #t: any;\n",
            ctor_sig!(),
            p.pre,
            ctor_opts!(),
            &p.ctor,
        ]
        .concat();
        assert!(head.starts_with(&want), "{labels:?}");
        let dec = [
            "    const dec = (input: any, n: number): string => {\n",
            "    const flags: number = +n;\n",
            &p.decode,
            "    };\n",
        ]
        .concat();
        assert_eq!(&head[want.len()..], dec, "{labels:?}");
        // the dispatch reads nothing of the `decode` method's head
        assert!(!head.contains("stream"), "{labels:?}");
    }
}

#[test]
fn the_utf8_class_is_its_parts() {
    assert_eq!(class_body(&parts(&Labels::Utf8)), UTF8);
}

#[test]
fn the_run_time_class_is_unchanged_by_its_parts() {
    let replacement = Encoding::Replacement as u8;
    let want = [
        fields!(),
        "  #state: any = new Uint8Array(7);\n",
        ctor_sig!(),
        "    label = `${label}`;\n",
        ctor_opts!(),
        "    const k: number = __torajs_text_label_index(label);\n",
        &format!("    if (k < 0 || k === {replacement}) {{\n      "),
        reject!(),
        "\n    }\n",
        "    this.#encoding = __torajs_text_encoding_name(label);\n",
        "    this.#state[6] = k;\n",
        "  }\n",
        decode_head!(),
        "    return __torajs_text_decode_kind(input, this.#state, flags);\n",
        "  }\n",
        tail!(),
    ]
    .concat();
    assert_eq!(body(&Labels::Runtime), want);
}
