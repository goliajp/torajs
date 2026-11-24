//! WHATWG Streams as injected TypeScript, by group, each only for a
//! program with a free read of one of its names (or a read of
//! `globalThis.<name>`, also through a cast, or the name in a type
//! position):
//!
//! - the readable group: `ReadableStream`,
//!   `ReadableStreamDefaultReader`, `ReadableStreamDefaultController`
//!   ([`super::streams_readable_src`], [`super::streams_readable_api_src`]);
//! - the writable group: `WritableStream`,
//!   `WritableStreamDefaultWriter`, `WritableStreamDefaultController`
//!   ([`super::streams_writable_src`], [`super::streams_writable_api_src`]);
//! - the transform group: `TransformStream`,
//!   `TransformStreamDefaultController` ([`super::streams_transform_src`]),
//!   which brings the readable and the writable group for its two sides;
//! - `TextEncoderStream`, `TextDecoderStream`, `CompressionStream` and
//!   `DecompressionStream`, each on its own ([`super::transform_kinds`]),
//!   which bring the transform group they are set up over, its two
//!   public classes only for a program that reads one of them or can
//!   reach the global object as a value ([`super::global_reach::reaches`]);
//! - `pipeTo` and `pipeThrough`, each for a program with the readable
//!   group that spells it ([`super::streams_pipe_src`]); they follow a
//!   signal only when the program has the abort classes, and never
//!   bring them;
//! - the abort classes, for a program with the writable group that
//!   spells `signal` ([`wants_signal`]): the controller's `signal`
//!   attribute is an `AbortSignal`, and a program that never spells the
//!   name gets a controller without it;
//! - `CountQueuingStrategy` and `ByteLengthQueuingStrategy`, each on
//!   its own ([`super::streams_queue_src`]).
//!
//! A program that declares one of the names keeps its own, and the
//! injected class takes a hidden binding name ([`super::hidden_names`]),
//! still the global object's property of the name. A bare reference to an
//! injected generic class takes its default type argument
//! ([`super::streams_ann`]).

use super::super::scoped_type_decls::stream_names::{
    BYTE, COUNT, R_CTL, R_READER, R_STREAM, T_CTL, T_STREAM, W_CTL, W_STREAM, W_WRITER,
};
use super::super::{Ast, StreamTypeNames};
use super::hidden_names::Binding;
use super::streams_pipe_src as pipe;
use super::streams_queue_src::{BYTE_SRC, COUNT_SRC, QUEUE_SRC};
use super::streams_readable_api_src::READABLE_SRC;
use super::streams_readable_src::READABLE_OPS_SRC;
use super::streams_transform_src as ts;
use super::streams_writable_api_src::{WRITABLE_SRC, WS_SIGNAL_GET_SRC};
use super::streams_writable_src::{WRITABLE_OPS_SRC, WS_ABORT_SIGNAL_SRC};
use super::transform_kinds::{self as kinds, Kinds};

pub(super) use super::super::scoped_type_decls::stream_names::spelled;

/// The writable group is read and the program spells `signal`, so the
/// controller's `signal` needs the abort classes before this injection
/// runs. The spelling is checked first: it is one arena scan, where the
/// free reads walk the whole program. `cast` is the names read off
/// `globalThis` through a cast.
pub(super) fn wants_signal(ast: &Ast, cast: StreamTypeNames) -> bool {
    if !super::spells_name(ast, "signal") {
        return false;
    }
    let free = super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts);
    [W_STREAM, W_WRITER, W_CTL].iter().any(|name| {
        cast.has(name)
            || super::reads_through_global_object(ast, name)
            || free.iter().any(|n| n == name)
    })
}

/// Run only for a program that spells one of the names, or writes one
/// in a type position (`types`), which reads it as the injected class
/// just as a free read does; `signal` is the name the injected
/// `AbortSignal` class is declared as, when the program has one; `cast`
/// is the names read off `globalThis` through a cast. Answers the names
/// the injected classes are declared as, for structuredClone's
/// DataCloneError.
#[inline(never)]
pub(super) fn inject(
    ast: &mut Ast,
    signal: Option<&'static str>,
    types: StreamTypeNames,
    cast: StreamTypeNames,
) -> Vec<&'static str> {
    let free = super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts);
    let read = |name: &str| {
        types.has(name)
            || cast.has(name)
            || super::reads_through_global_object(ast, name)
            || free.iter().any(|n| n == name)
    };
    // a transform stream's two sides are a readable and a writable
    // stream, and a text or compression stream is a transform stream set up
    let set_up = Kinds::read(read);
    let transform = read(T_STREAM) || read(T_CTL) || set_up.any();
    let readable = transform || read(R_STREAM) || read(R_READER) || read(R_CTL);
    let writable = transform || read(W_STREAM) || read(W_WRITER) || read(W_CTL);
    let (count, byte) = (read(COUNT), read(BYTE));
    if !readable && !writable && !count && !byte {
        return Vec::new();
    }
    let mut src = String::new();
    let mut classes = Vec::new();
    let direct = |s: &'static str| if transform { s } else { "" };
    if transform {
        src.push_str(ts::TS_DIRECT_DECL);
    }
    if readable || writable {
        let queue = (QUEUE_SRC.replace("$TS_DIRECT1", direct(ts::TS_DIRECT1_SRC)))
            .replace("$TS_DIRECT0", direct(ts::TS_DIRECT0_SRC));
        src.push_str(&queue);
    }
    let w_stream = writable.then(|| Binding::of(ast, W_STREAM));
    let r_stream = readable.then(|| Binding::of(ast, R_STREAM));
    let pipes = readable.then(|| spells_pipes(ast));
    let (pipe_method, pipe_ops) = match pipes.filter(|p| p.to || p.through) {
        Some(p) => pipe_src(w_stream.as_ref().map(|b| b.class), signal, p),
        None => (String::new(), String::new()),
    };
    let sides = (r_stream.as_ref().map(|b| b.class)).zip(w_stream.as_ref().map(|b| b.class));
    if let Some(s) = r_stream {
        let r = Binding::of(ast, R_READER);
        let c = Binding::of(ast, R_CTL);
        src.push_str(READABLE_OPS_SRC);
        let api = (READABLE_SRC.replace("$PIPE", &pipe_method))
            .replace("$RSTREAM", s.class)
            .replace("$RREADER", r.class)
            .replace("$RCTL", c.class);
        src.push_str(&api);
        classes.extend([s, r, c]);
    }
    if let Some(s) = w_stream {
        let w = Binding::of(ast, W_WRITER);
        let c = Binding::of(ast, W_CTL);
        let (abort, get) = match signal {
            Some(sig) => (
                WS_ABORT_SIGNAL_SRC.replace("$S", sig),
                WS_SIGNAL_GET_SRC.replace("$S", sig),
            ),
            None => (String::new(), String::new()),
        };
        let ops = (WRITABLE_OPS_SRC.replace("$WS_ABORT_SIGNAL", &abort))
            .replace("$TS_DIRECT_W", direct(ts::TS_DIRECT_W_SRC));
        src.push_str(&ops);
        let api = (WRITABLE_SRC.replace("$WS_SIGNAL_GET", &get))
            .replace("$WSTREAM", s.class)
            .replace("$WWRITER", w.class)
            .replace("$WCTL", c.class);
        src.push_str(&api);
        classes.extend([s, w, c]);
    }
    if let Some((rs, ws)) = sides.filter(|_| transform) {
        src.push_str(&(ts::TRANSFORM_OPS_SRC.replace("$RSTREAM", rs)).replace("$WSTREAM", ws));
        // a set-up stream never hands out its controller, so only a
        // program that names the classes, as a value or a type, or can
        // reach them through the global object, gets them
        let public = read(T_STREAM) || read(T_CTL) || super::global_reach::reaches(ast);
        let mut ctl = None;
        if public {
            let t = Binding::of(ast, T_STREAM);
            let c = Binding::of(ast, T_CTL);
            let api = (ts::TRANSFORM_API_SRC.replace("$TSTREAM", t.class))
                .replace("$TCTL", c.class)
                .replace("$RSTREAM", rs)
                .replace("$WSTREAM", ws);
            src.push_str(&api);
            ctl = Some(c.class);
            classes.extend([t, c]);
        }
        let (set_up_src, set_up_classes) = kinds::transform_kinds(ast, set_up, ctl, rs, ws);
        src.push_str(&set_up_src);
        classes.extend(set_up_classes);
    }
    src.push_str(&pipe_ops);
    for (on, name, kind_src, slot) in [
        (count, COUNT, COUNT_SRC, "$COUNTQ"),
        (byte, BYTE, BYTE_SRC, "$BYTEQ"),
    ] {
        if on {
            let b = Binding::of(ast, name);
            src.push_str(&kind_src.replace(slot, b.class));
            classes.push(b);
        }
    }
    for b in &classes {
        src = b.on_global(ast, &src);
    }
    super::parse_in_front(ast, &src, "Streams");
    let generic: Vec<(&str, usize)> = (classes.iter())
        .filter(|b| !b.own)
        .filter_map(|b| match b.class {
            R_STREAM | W_STREAM => Some((b.class, 1)),
            T_STREAM => Some((b.class, 2)),
            _ => None,
        })
        .collect();
    super::streams_ann::fill_defaults(ast, &generic);
    // lib.dom declares these four generic too; their type argument
    // names the chunk, which they hold as `any`
    let plain: Vec<&str> = (classes.iter())
        .filter(|b| !b.own && [R_READER, R_CTL, W_WRITER, T_CTL].contains(&b.class))
        .map(|b| b.class)
        .collect();
    super::streams_ann::drop_args(ast, &plain);
    classes.iter().map(|b| b.class).collect()
}

/// The pipe methods the program spells, for the readable class, and the
/// operations they run on, given the names the writable and the abort
/// signal classes are declared as.
fn pipe_src(w_stream: Option<&str>, signal: Option<&str>, spelled: Pipes) -> (String, String) {
    let pick = |on: bool, s: &str| if on { s.to_string() } else { String::new() };
    let Some(w) = w_stream else {
        let method = pick(spelled.to, pipe::PIPE_NONE_SRC)
            + &pick(spelled.through, pipe::PIPE_THROUGH_NONE_SRC);
        return (method, String::new());
    };
    let (check, start, off) = match signal {
        Some(_) => (
            pipe::PIPE_SIGNAL_CHECK,
            pipe::PIPE_SIGNAL_START,
            pipe::PIPE_SIGNAL_OFF,
        ),
        None => (pipe::PIPE_NO_SIGNAL_CHECK, "", ""),
    };
    let method = (pick(spelled.to, pipe::PIPE_SRC)
        + &pick(spelled.through, pipe::PIPE_THROUGH_SRC))
        .replace("$PIPE_SIGNAL_CHECK", check)
        .replace("$WSTREAM", w);
    let ops =
        (pipe::PIPE_OPS_SRC.replace("$PIPE_SIGNAL_START", start)).replace("$PIPE_SIGNAL_OFF", off);
    match signal {
        Some(s) => (method.replace("$S", s), ops.replace("$S", s)),
        None => (method, ops),
    }
}

/// Which of the two pipe methods the program spells.
#[derive(Clone, Copy)]
struct Pipes {
    to: bool,
    through: bool,
}

/// The program spells `pipeTo` or `pipeThrough` as a member or a
/// string, the ways a read of the method is written; one scan answers
/// both.
fn spells_pipes(ast: &Ast) -> Pipes {
    use super::super::Expr;
    let mut p = Pipes {
        to: false,
        through: false,
    };
    for e in &ast.exprs {
        match e {
            Expr::Member { name, .. } | Expr::OptChain { name, .. } => {
                p.to |= name == "pipeTo";
                p.through |= name == "pipeThrough";
            }
            Expr::String(s) => {
                p.to |= s == "pipeTo";
                p.through |= s == "pipeThrough";
            }
            _ => {}
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> (Vec<&'static str>, Ast) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        let cast = super::super::global_reach::cast_reads(&ast);
        let classes = inject(&mut ast, None, types, cast);
        (classes, ast)
    }

    #[test]
    fn a_read_of_one_readable_name_brings_the_group() {
        for src in [
            "const r = new ReadableStream();\nconsole.log(r.locked);\n",
            "console.log(typeof ReadableStreamDefaultReader);\n",
            "console.log(globalThis.ReadableStreamDefaultController);\n",
            "console.log((globalThis as any).ReadableStream);\n",
        ] {
            let (classes, ast) = injected(src);
            assert_eq!(classes.len(), 3, "{src}");
            for n in [
                "ReadableStream",
                "ReadableStreamDefaultReader",
                "ReadableStreamDefaultController",
            ] {
                assert!(toplevel_binds(&ast, n), "{src} {n}");
            }
            assert!(!toplevel_binds(&ast, "CountQueuingStrategy"), "{src}");
        }
    }

    #[test]
    fn a_read_of_one_writable_name_brings_only_that_group() {
        let (classes, ast) = injected("const w = new WritableStream();\nconsole.log(w.locked);\n");
        assert_eq!(classes.len(), 3);
        for n in [
            "WritableStream",
            "WritableStreamDefaultWriter",
            "WritableStreamDefaultController",
        ] {
            assert!(toplevel_binds(&ast, n), "{n}");
        }
        assert!(!toplevel_binds(&ast, "ReadableStream"));
    }

    #[test]
    fn a_pipe_brings_no_abort_class() {
        let src = "new ReadableStream().pipeTo(new WritableStream());\n";
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        crate::ast::inject_web_globals(&mut ast, types);
        assert!(toplevel_binds(&ast, "ReadableStream"));
        for n in [
            "AbortSignal",
            "AbortController",
            "EventTarget",
            "DOMException",
        ] {
            assert!(!toplevel_binds(&ast, n), "{n}");
        }
    }

    fn wants_signal(src: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        let ast: Ast = parser::parse(src, &tokens).expect("parses");
        let cast = super::super::global_reach::cast_reads(&ast);
        super::wants_signal(&ast, cast)
    }

    #[test]
    fn a_writable_program_that_spells_signal_wants_the_abort_classes() {
        for src in [
            "new WritableStream({ start(c: any) { console.log(c.signal); } });\n",
            "new WritableStream({ start(c: any) { console.log(c?.signal); } });\n",
            "new WritableStream({ start({ signal }: any) { console.log(signal); } });\n",
            "new WritableStream({ start(c: any) { console.log(\"signal\" in c); } });\n",
            "console.log(globalThis.WritableStreamDefaultController, \"signal\");\n",
            "console.log((globalThis as any).WritableStream, \"signal\");\n",
        ] {
            assert!(wants_signal(src), "{src}");
        }
    }

    #[test]
    fn signal_alone_or_the_writable_group_alone_wants_nothing() {
        for src in [
            "new WritableStream({ start(c: any) { console.log(c.desiredSize); } });\n",
            "const o = { signal: 1 };\nconsole.log(o.signal);\n",
            "new ReadableStream().pipeTo(new WritableStream());\n",
            "class WritableStream {}\nconsole.log(new WritableStream(), \"signal\");\n",
        ] {
            assert!(!wants_signal(src), "{src}");
        }
    }

    #[test]
    fn each_strategy_comes_only_with_its_name() {
        let (classes, ast) =
            injected("console.log(new CountQueuingStrategy({ highWaterMark: 1 }));\n");
        assert_eq!(classes, ["CountQueuingStrategy"]);
        assert!(!toplevel_binds(&ast, "ReadableStream"));
        assert!(!toplevel_binds(&ast, "ByteLengthQueuingStrategy"));
    }

    #[test]
    fn no_free_read_injects_nothing() {
        for src in [
            "console.log(1);\n",
            "const o = { ReadableStream: 1 };\nconsole.log(o.ReadableStream);\n",
            "function f(ReadableStream: number) { return ReadableStream; }\nconsole.log(f(1));\n",
        ] {
            assert!(injected(src).0.is_empty(), "{src}");
        }
    }

    fn news(ast: &Ast, class: &str) -> bool {
        (ast.exprs.iter())
            .any(|e| matches!(e, crate::ast::Expr::New { class_name, .. } if class_name == class))
    }

    fn reads_direct(ast: &Ast) -> bool {
        (ast.exprs.iter()).any(|e| matches!(e, crate::ast::Expr::Ident(n) if n == "__TS_DIRECT"))
    }

    #[test]
    fn a_read_of_one_transform_name_brings_both_sides() {
        for src in [
            "console.log(new TransformStream().readable);\n",
            "console.log(typeof TransformStreamDefaultController);\n",
        ] {
            let (classes, ast) = injected(src);
            assert_eq!(classes.len(), 8, "{src}");
            for n in [
                "ReadableStream",
                "WritableStream",
                "TransformStream",
                "TransformStreamDefaultController",
            ] {
                assert!(toplevel_binds(&ast, n), "{src} {n}");
            }
            assert!(toplevel_binds(&ast, "__TS_DIRECT"), "{src}");
            for n in ["AbortSignal", "CountQueuingStrategy"] {
                assert!(!toplevel_binds(&ast, n), "{src} {n}");
            }
        }
    }

    #[test]
    fn a_stream_program_without_the_transform_group_has_no_direct_calls() {
        for src in [
            "new ReadableStream().pipeTo(new WritableStream());\n",
            "console.log(new WritableStream(), new ReadableStream());\n",
            "const o = { TransformStream: 1 };\nconsole.log(o.TransformStream, new ReadableStream());\n",
        ] {
            let (classes, ast) = injected(src);
            assert!(!classes.is_empty(), "{src}");
            assert!(!toplevel_binds(&ast, "TransformStream"), "{src}");
            assert!(!toplevel_binds(&ast, "__TS_DIRECT"), "{src}");
            assert!(!reads_direct(&ast), "{src}");
        }
    }

    #[test]
    fn the_transform_group_builds_its_sides_by_their_binding_names() {
        let src = "class WritableStream {}\nclass TransformStream {}\nconsole.log(new WritableStream(), typeof TransformStreamDefaultController);\n";
        let (classes, ast) = injected(src);
        assert!(classes.contains(&"__WritableStream"));
        assert!(classes.contains(&"__TransformStream"));
        assert!(news(&ast, "__WritableStream"));
        assert!(news(&ast, "ReadableStream"));
        assert!(toplevel_binds(&ast, "__TransformStream"));
        assert!(toplevel_binds(&ast, "TransformStreamDefaultController"));
    }

    #[test]
    fn each_pipe_method_comes_only_with_its_spelling() {
        let methods = |src: &str| {
            let tokens = lexer::tokenize(src).expect("lexes");
            let ast: Ast = parser::parse(src, &tokens).expect("parses");
            let p = super::spells_pipes(&ast);
            let (m, _) = super::pipe_src(None, None, p);
            (m.contains("pipeTo("), m.contains("pipeThrough("))
        };
        assert_eq!(methods("new ReadableStream().pipeTo(1);\n"), (true, false));
        assert_eq!(
            methods("new ReadableStream().pipeThrough(1);\n"),
            (false, true)
        );
        assert_eq!(
            methods("new ReadableStream()[\"pipeThrough\"];\n"),
            (false, true)
        );
        // without the writable group the pair's writable is still read
        let (none, _) = super::pipe_src(
            None,
            None,
            super::Pipes {
                to: false,
                through: true,
            },
        );
        assert!(none.contains("transform.writable"));
        assert!(none.contains("throw new TypeError"));
        let (classes, _) = injected("console.log(new ReadableStream().pipeThrough({}));\n");
        assert_eq!(classes.len(), 3);
    }

    fn news_count(ast: &Ast, class: &str) -> usize {
        (ast.exprs.iter())
            .filter(
                |e| matches!(e, crate::ast::Expr::New { class_name, .. } if class_name == class),
            )
            .count()
    }

    #[test]
    fn a_text_encoder_stream_brings_the_transform_records_and_only_itself() {
        let (classes, ast) = injected("console.log(new TextEncoderStream().readable);\n");
        assert_eq!(classes.len(), 7);
        for n in [
            "ReadableStream",
            "WritableStream",
            "__TSStream",
            "TextEncoderStream",
            "__ts_setup",
        ] {
            assert!(toplevel_binds(&ast, n), "{n}");
        }
        for n in [
            "TransformStream",
            "TransformStreamDefaultController",
            "TextDecoderStream",
            "AbortSignal",
            "CountQueuingStrategy",
        ] {
            assert!(!toplevel_binds(&ast, n), "{n}");
        }
    }

    #[test]
    fn a_text_decoder_stream_brings_only_itself_besides_the_group() {
        let (classes, ast) = injected("console.log(typeof TextDecoderStream);\n");
        assert_eq!(classes.len(), 7);
        for n in ["TextDecoderStream", "__ts_setup"] {
            assert!(toplevel_binds(&ast, n), "{n}");
        }
        for n in [
            "TransformStream",
            "TextEncoderStream",
            "TextDecoder",
            "AbortSignal",
        ] {
            assert!(!toplevel_binds(&ast, n), "{n}");
        }
        // declared beside a program's own class of the name
        let src = "class TextDecoderStream {}\nconsole.log(globalThis.TextDecoderStream, new TextEncoderStream());\n";
        let (classes, ast) = injected(src);
        assert!(classes.contains(&"__TextDecoderStream"));
        assert!(classes.contains(&"TextEncoderStream"));
        assert!(toplevel_binds(&ast, "__TextDecoderStream"));
        assert_eq!(news_count(&ast, "$TCTL"), 0);
    }

    #[test]
    fn only_a_text_stream_sets_a_transform_stream_up() {
        for src in [
            "console.log(new TransformStream().readable);\n",
            "console.log(new ReadableStream(), new TextEncoder());\n",
        ] {
            let (_, ast) = injected(src);
            assert!(!toplevel_binds(&ast, "__ts_setup"), "{src}");
            assert!(!toplevel_binds(&ast, "TextEncoderStream"), "{src}");
        }
    }

    #[test]
    fn a_text_stream_sets_up_over_the_hidden_controller() {
        // a read of the global object's TextEncoderStream reads that one
        // name, which reaches no transform class
        let src = "class TransformStreamDefaultController {}\nclass TextEncoderStream {}\nconsole.log(new TransformStreamDefaultController(), globalThis.TextEncoderStream);\n";
        let (classes, ast) = injected(src);
        assert!(classes.contains(&"__TextEncoderStream"));
        assert!(!classes.contains(&"__TransformStreamDefaultController"));
        assert_eq!(news_count(&ast, "__TransformStreamDefaultController"), 0);
        let src = "class TransformStreamDefaultController {}\nclass TextEncoderStream {}\nconsole.log(new TransformStreamDefaultController(), globalThis.TextEncoderStream, TransformStream);\n";
        let (classes, ast) = injected(src);
        assert!(classes.contains(&"__TransformStreamDefaultController"));
        assert!(classes.contains(&"__TextEncoderStream"));
        assert!(toplevel_binds(&ast, "__TextEncoderStream"));
        // the transform stream's constructor and `__ts_setup`
        assert_eq!(news_count(&ast, "__TransformStreamDefaultController"), 2);
        assert_eq!(news_count(&ast, "$TCTL"), 0);
        let src = "console.log(new TextEncoderStream(), TransformStreamDefaultController);\n";
        let (_, ast) = injected(src);
        assert_eq!(news_count(&ast, "TransformStreamDefaultController"), 2);
    }

    #[test]
    fn a_name_only_in_a_type_position_brings_its_group() {
        use crate::ast::scoped_type_decls::stream_names::*;
        for (name, n) in [
            (R_STREAM, 3),
            (R_READER, 3),
            (R_CTL, 3),
            (W_STREAM, 3),
            (W_WRITER, 3),
            (W_CTL, 3),
            (T_STREAM, 8),
            (T_CTL, 8),
            (COUNT, 1),
            (BYTE, 1),
            (T_ENC, 7),
            (T_DEC, 7),
            (CS, 7),
            (DS, 7),
        ] {
            let src = format!("let x: {name} | null = null;\nconsole.log(x === null);\n");
            let (classes, ast) = injected(&src);
            assert_eq!(classes.len(), n, "{name}");
            assert!(toplevel_binds(&ast, name), "{name}");
        }
        // the program's own type of the name brings nothing
        let (classes, _) = injected(
            "type ReadableStream = { n: number };\nconst r: ReadableStream = { n: 1 };\nconsole.log(r.n);\n",
        );
        assert!(classes.is_empty());
    }

    #[test]
    fn a_set_up_stream_gets_the_public_classes_only_when_they_are_reachable() {
        for src in [
            "console.log(new CompressionStream(\"gzip\"));\n",
            // a read of one name off the global object reaches no class
            "console.log(new CompressionStream(\"gzip\"), (globalThis as any).Math === Math);\n",
            "console.log(new CompressionStream(\"gzip\"), globalThis.CompressionStream);\n",
            "console.log(new CompressionStream(\"gzip\"), (globalThis as any).ReadableStream);\n",
        ] {
            let (classes, ast) = injected(src);
            assert!(!classes.contains(&"TransformStream"), "{src}");
            assert_eq!(
                news_count(&ast, "TransformStreamDefaultController"),
                0,
                "{src}"
            );
        }
        for src in [
            "console.log(new CompressionStream(\"gzip\"), TransformStream);\n",
            "console.log(new CompressionStream(\"gzip\"), Object.keys(globalThis));\n",
            "console.log(new CompressionStream(\"gzip\"), (globalThis as any).TransformStream);\n",
            "console.log(new CompressionStream(\"gzip\"), (globalThis as any).parseInt(\"1\"));\n",
            // a name in a type position reads the class as a value read does
            "let t: TransformStream | null = null;\nconsole.log(new CompressionStream(\"gzip\"));\n",
            "let k: TransformStreamDefaultController | null = null;\nconsole.log(new TextEncoderStream());\n",
        ] {
            let (classes, ast) = injected(src);
            assert!(classes.contains(&"TransformStream"), "{src}");
            assert!(
                classes.contains(&"TransformStreamDefaultController"),
                "{src}"
            );
            // the transform stream's constructor and `__ts_setup`
            assert_eq!(
                news_count(&ast, "TransformStreamDefaultController"),
                2,
                "{src}"
            );
        }
    }

    /// Some statement defines `name` on the global object as `class`.
    fn defines(ast: &Ast, name: &str, class: &str) -> bool {
        use crate::ast::Expr;
        let is = |e, want: &dyn Fn(&Expr) -> bool| want(ast.get_expr(e));
        (ast.exprs.iter()).any(|e| match e {
            Expr::Call { callee, args } if args.len() == 2 => {
                is(
                    *callee,
                    &|c| matches!(c, Expr::Ident(n) if n == "__torajs_global_fn_declare"),
                ) && is(args[0], &|a| matches!(a, Expr::String(s) if s == name))
                    && is(args[1], &|a| matches!(a, Expr::Ident(n) if n == class))
            }
            _ => false,
        })
    }

    #[test]
    fn the_global_object_keeps_the_class_beside_a_declaration_of_the_name() {
        let src = "class ReadableStream {}\nconsole.log((globalThis as any).ReadableStream);\n";
        let (_, ast) = injected(src);
        assert!(defines(&ast, "ReadableStream", "__ReadableStream"));
        assert!(!defines(&ast, "ReadableStream", "ReadableStream"));
        // a script's class declaration is no property of the global object
        let script = |src: &str| {
            let tokens = lexer::tokenize(src).expect("lexes");
            let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
            ast.sloppy_script_goal = true;
            let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
            let cast = super::super::global_reach::cast_reads(&ast);
            inject(&mut ast, None, types, cast);
            ast
        };
        assert!(defines(&script(src), "ReadableStream", "__ReadableStream"));
        // a script's top-level function or `var` of the name is that property
        for src in [
            "function ReadableStream() { return 1; }\nconsole.log((globalThis as any).ReadableStream);\n",
            "var ReadableStream = 5;\nconsole.log((globalThis as any).ReadableStream);\n",
        ] {
            let ast = script(src);
            assert!(toplevel_binds(&ast, "__ReadableStream"), "{src}");
            assert!(
                !defines(&ast, "ReadableStream", "__ReadableStream"),
                "{src}"
            );
        }
    }

    #[test]
    fn a_declaration_of_one_name_hides_the_injected_class() {
        let src = "class ReadableStream {}\nconsole.log(new ReadableStream(), typeof ReadableStreamDefaultReader);\n";
        let (classes, ast) = injected(src);
        assert!(classes.contains(&"__ReadableStream"));
        assert!(toplevel_binds(&ast, "__ReadableStream"));
        assert!(toplevel_binds(&ast, "ReadableStreamDefaultReader"));
    }
}
