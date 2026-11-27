//! The classes set up over the transform group through `__ts_setup`
//! rather than the public `TransformStream` constructor:
//! `TextEncoderStream` and `TextDecoderStream` ([`super::text_streams_src`])
//! and `CompressionStream` and `DecompressionStream`
//! ([`super::compression_streams_src`]). Each
//! comes only with a read of its name, and brings the transform group's
//! record and operations, not its public classes; `__ts_setup` is
//! spliced once for all of them.

use super::super::Ast;
use super::super::scoped_type_decls::stream_names::{CS, DS, T_DEC, T_ENC};
use super::compression_streams_src as compression;
use super::hidden_names::Binding;
use super::text_streams_src as text;

/// Which of the set-up classes the program reads.
#[derive(Clone, Copy)]
pub(super) struct Kinds {
    enc: bool,
    dec: bool,
    cs: bool,
    ds: bool,
}

impl Kinds {
    /// The classes `read` answers true for.
    pub(super) fn read(read: impl Fn(&str) -> bool) -> Kinds {
        Kinds {
            enc: read(T_ENC),
            dec: read(T_DEC),
            cs: read(CS),
            ds: read(DS),
        }
    }

    /// Every class a unit compiled apart can hold: the decoder's body
    /// is written for each program's own text codec, so it is left out.
    pub(super) fn unit() -> Kinds {
        Kinds {
            enc: true,
            dec: false,
            cs: true,
            ds: true,
        }
    }

    /// Whether the program reads any of them.
    pub(super) fn any(self) -> bool {
        self.enc || self.dec || self.cs || self.ds
    }
}

/// The set-up classes the program reads, over the transform group whose
/// controller class is declared as `ctl` (`None` when the program does
/// not get the group's public classes) and whose sides as `rs` and
/// `ws`, with their bindings (`bind`).
pub(super) fn transform_kinds(
    ast: &Ast,
    kinds: Kinds,
    ctl: Option<&str>,
    (rs, ws): (&str, &str),
    bind: &dyn Fn(&'static str) -> Binding,
) -> (String, Vec<Binding>) {
    let mut src = String::new();
    if kinds.any() {
        let public = (ctl.map(|c| text::TS_SETUP_PUB_SRC.replace("$TCTL", c))).unwrap_or_default();
        src.push_str(&text::TS_SETUP_SRC.replace("$TS_SETUP_PUB", &public));
    }
    let (text_src, mut classes) = text_streams(ast, kinds, bind);
    src.push_str(&text_src);
    let (cs_src, cs_classes) = compression_streams(kinds, bind);
    src.push_str(&cs_src);
    classes.extend(cs_classes);
    let src = (src.replace("$RSTREAM", rs)).replace("$WSTREAM", ws);
    (src, classes)
}

/// The text stream classes the program reads.
fn text_streams(
    ast: &Ast,
    kinds: Kinds,
    bind: &dyn Fn(&'static str) -> Binding,
) -> (String, Vec<Binding>) {
    let enc = kinds.enc.then(|| bind(T_ENC));
    let dec = kinds.dec.then(|| bind(T_DEC));
    let mut src = String::new();
    if let Some(e) = &enc {
        src.push_str(&text::ENCODER_SRC.replace("$TES", e.class));
    }
    if let Some(d) = &dec {
        let tail = text::DECODER_TAIL_SRC.replace("$TDS", d.class);
        let body = super::text_codec::decoder_stream_body(ast, T_DEC, text::DECODER_FIELDS, &tail);
        src.push_str(&format!("\nclass {} {body}\n", d.class));
    }
    (src, enc.into_iter().chain(dec).collect())
}

/// The compression stream classes the program reads; each state size
/// is the encoder's or the decoder's in the torajs-flate this compiler
/// is built with, which is the one the runtime links.
fn compression_streams(
    kinds: Kinds,
    bind: &dyn Fn(&'static str) -> Binding,
) -> (String, Vec<Binding>) {
    let mut src = String::new();
    let mut classes = Vec::new();
    for (on, name, class_src, slot, size) in [
        (
            kinds.cs,
            CS,
            compression::COMPRESSION_SRC,
            "$CS",
            torajs_flate::deflate::Deflate::SIZE,
        ),
        (
            kinds.ds,
            DS,
            compression::DECOMPRESSION_SRC,
            "$DS",
            torajs_flate::inflate::Inflate::SIZE,
        ),
    ] {
        if on {
            let b = bind(name);
            let s = class_src.replace(slot, b.class);
            src.push_str(&s.replace("$SIZE", &size.to_string()));
            classes.push(b);
        }
    }
    (src, classes)
}

#[cfg(test)]
mod tests {
    use super::super::inject_streams::inject;
    use crate::ast::{Ast, Expr, Stmt, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> (Vec<&'static str>, Ast) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        let classes = inject(&mut ast, None, types);
        (classes, ast)
    }

    fn setups(ast: &Ast) -> usize {
        (ast.stmts.iter())
            .filter(|s| matches!(s, Stmt::FnDecl { name, .. } if name == "__ts_setup"))
            .count()
    }

    #[test]
    fn a_compression_stream_brings_the_transform_records_and_only_itself() {
        let (classes, ast) = injected("console.log(new CompressionStream(\"gzip\").readable);\n");
        assert_eq!(classes.len(), 7);
        for n in ["__TSStream", "CompressionStream", "__ts_setup"] {
            assert!(toplevel_binds(&ast, n), "{n}");
        }
        for n in [
            "TransformStream",
            "TransformStreamDefaultController",
            "TextEncoderStream",
            "TextDecoderStream",
        ] {
            assert!(!toplevel_binds(&ast, n), "{n}");
        }
        assert_eq!(setups(&ast), 1);
    }

    #[test]
    fn the_set_up_function_is_declared_once_for_every_kind() {
        let src = "console.log(TextEncoderStream, TextDecoderStream, CompressionStream);\n";
        let (classes, ast) = injected(src);
        assert_eq!(classes.len(), 9);
        assert_eq!(setups(&ast), 1);
    }

    #[test]
    fn the_state_array_has_the_encoder_size() {
        let (_, ast) = injected("console.log(typeof CompressionStream);\n");
        let size = torajs_flate::deflate::Deflate::SIZE as f64;
        assert!((ast.exprs.iter()).any(|e| matches!(e, Expr::Number(n) if *n == size)));
    }

    #[test]
    fn each_compression_class_comes_only_with_its_name() {
        let (classes, ast) = injected("console.log(new DecompressionStream(\"gzip\"));\n");
        assert_eq!(classes.len(), 7);
        assert!(toplevel_binds(&ast, "DecompressionStream"));
        assert!(!toplevel_binds(&ast, "CompressionStream"));
        let size = torajs_flate::inflate::Inflate::SIZE as f64;
        assert!((ast.exprs.iter()).any(|e| matches!(e, Expr::Number(n) if *n == size)));
        let (classes, ast) = injected("console.log(CompressionStream, DecompressionStream);\n");
        assert_eq!(classes.len(), 8);
        assert_eq!(setups(&ast), 1);
    }

    #[test]
    fn a_declared_compression_stream_hides_the_injected_class() {
        let src = "class CompressionStream {}\nconsole.log(globalThis.CompressionStream);\n";
        let (classes, ast) = injected(src);
        assert!(classes.contains(&"__CompressionStream"));
        assert!(toplevel_binds(&ast, "__CompressionStream"));
    }
}
