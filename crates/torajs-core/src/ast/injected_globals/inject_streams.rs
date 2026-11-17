//! WHATWG Streams as injected TypeScript, by group, each only for a
//! program with a free read of one of its names (or a read of
//! `globalThis.<name>`):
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
//! - `pipeTo`, for a program with the readable group that spells it
//!   ([`super::streams_pipe_src`]); it follows a signal only when the
//!   program has the abort classes, and never brings them;
//! - the abort classes, for a program with the writable group that
//!   spells `signal` ([`wants_signal`]): the controller's `signal`
//!   attribute is an `AbortSignal`, and a program that never spells the
//!   name gets a controller without it;
//! - `CountQueuingStrategy` and `ByteLengthQueuingStrategy`, each on
//!   its own ([`super::streams_queue_src`]).
//!
//! A program that declares one of the names keeps its own, and the
//! injected class takes a hidden binding name. A bare reference to an
//! injected generic class takes its default type argument
//! ([`super::streams_ann`]).

use super::super::{Ast, toplevel_binds};
use super::streams_pipe_src as pipe;
use super::streams_queue_src::{BYTE_SRC, COUNT_SRC, QUEUE_SRC};
use super::streams_readable_api_src::READABLE_SRC;
use super::streams_readable_src::READABLE_OPS_SRC;
use super::streams_transform_src as ts;
use super::streams_writable_api_src::{WRITABLE_SRC, WS_SIGNAL_GET_SRC};
use super::streams_writable_src::{WRITABLE_OPS_SRC, WS_ABORT_SIGNAL_SRC};

const R_STREAM: &str = "ReadableStream";
const R_READER: &str = "ReadableStreamDefaultReader";
const R_CTL: &str = "ReadableStreamDefaultController";
const W_STREAM: &str = "WritableStream";
const W_WRITER: &str = "WritableStreamDefaultWriter";
const W_CTL: &str = "WritableStreamDefaultController";
const T_STREAM: &str = "TransformStream";
const T_CTL: &str = "TransformStreamDefaultController";
const COUNT: &str = "CountQueuingStrategy";
const BYTE: &str = "ByteLengthQueuingStrategy";

/// One of the names this pass injects. The entry scan of
/// `injected_globals` asks this of every name it sees, which is the
/// only cost a program without streams pays.
pub(super) fn spelled(n: &str) -> bool {
    matches!(
        n,
        R_STREAM | R_READER | R_CTL | W_STREAM | W_WRITER | W_CTL | T_STREAM | T_CTL | COUNT | BYTE
    )
}

/// The writable group is read and the program spells `signal`, so the
/// controller's `signal` needs the abort classes before this injection
/// runs. The spelling is checked first: it is one arena scan, where the
/// free reads walk the whole program.
pub(super) fn wants_signal(ast: &Ast) -> bool {
    if !super::spells_name(ast, "signal") {
        return false;
    }
    let free = super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts);
    [W_STREAM, W_WRITER, W_CTL]
        .iter()
        .any(|name| super::reads_through_global_object(ast, name) || free.iter().any(|n| n == name))
}

/// Run only for a program that spells one of the names; `signal` is the
/// name the injected `AbortSignal` class is declared as, when the
/// program has one. Answers the names the injected classes are
/// declared as, for structuredClone's DataCloneError.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast, signal: Option<&'static str>) -> Vec<&'static str> {
    let free = super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts);
    let read = |name: &str| {
        super::reads_through_global_object(ast, name) || free.iter().any(|n| n == name)
    };
    // a transform stream's two sides are a readable and a writable stream
    let transform = read(T_STREAM) || read(T_CTL);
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
    let w_stream = writable.then(|| Binding::of(ast, W_STREAM, "__WritableStream"));
    let r_stream = readable.then(|| Binding::of(ast, R_STREAM, "__ReadableStream"));
    let (pipe_method, pipe_ops) = match readable && spells_pipe_to(ast) {
        true => pipe_src(w_stream.as_ref().map(|b| b.class), signal),
        false => (String::new(), String::new()),
    };
    let sides = (r_stream.as_ref().map(|b| b.class)).zip(w_stream.as_ref().map(|b| b.class));
    if let Some(s) = r_stream {
        let r = Binding::of(ast, R_READER, "__ReadableStreamDefaultReader");
        let c = Binding::of(ast, R_CTL, "__ReadableStreamDefaultController");
        src.push_str(READABLE_OPS_SRC);
        let api = (READABLE_SRC.replace("$PIPE", &pipe_method))
            .replace("$RSTREAM", s.class)
            .replace("$RREADER", r.class)
            .replace("$RCTL", c.class);
        src.push_str(&api);
        classes.extend([s, r, c]);
    }
    if let Some(s) = w_stream {
        let w = Binding::of(ast, W_WRITER, "__WritableStreamDefaultWriter");
        let c = Binding::of(ast, W_CTL, "__WritableStreamDefaultController");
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
        let t = Binding::of(ast, T_STREAM, "__TransformStream");
        let c = Binding::of(ast, T_CTL, "__TransformStreamDefaultController");
        let api = (ts::TRANSFORM_SRC.replace("$TSTREAM", t.class))
            .replace("$TCTL", c.class)
            .replace("$RSTREAM", rs)
            .replace("$WSTREAM", ws);
        src.push_str(&api);
        classes.extend([t, c]);
    }
    src.push_str(&pipe_ops);
    for (on, name, hidden, kind_src, slot) in [
        (count, COUNT, "__CountQueuingStrategy", COUNT_SRC, "$COUNTQ"),
        (
            byte,
            BYTE,
            "__ByteLengthQueuingStrategy",
            BYTE_SRC,
            "$BYTEQ",
        ),
    ] {
        if on {
            let b = Binding::of(ast, name, hidden);
            src.push_str(&kind_src.replace(slot, b.class));
            classes.push(b);
        }
    }
    for b in &classes {
        if !b.own {
            src = super::with_global_property(ast, &src, b.class);
        }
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

/// The `pipeTo` method for the readable class and the operations it
/// runs on, given the names the writable and the abort signal classes
/// are declared as.
fn pipe_src(w_stream: Option<&str>, signal: Option<&str>) -> (String, String) {
    let Some(w) = w_stream else {
        return (pipe::PIPE_NONE_SRC.to_string(), String::new());
    };
    let (check, start, off) = match signal {
        Some(_) => (
            pipe::PIPE_SIGNAL_CHECK,
            pipe::PIPE_SIGNAL_START,
            pipe::PIPE_SIGNAL_OFF,
        ),
        None => (pipe::PIPE_NO_SIGNAL_CHECK, "", ""),
    };
    let method = (pipe::PIPE_SRC.replace("$PIPE_SIGNAL_CHECK", check)).replace("$WSTREAM", w);
    let ops =
        (pipe::PIPE_OPS_SRC.replace("$PIPE_SIGNAL_START", start)).replace("$PIPE_SIGNAL_OFF", off);
    match signal {
        Some(s) => (method.replace("$S", s), ops.replace("$S", s)),
        None => (method, ops),
    }
}

/// The program spells `pipeTo` as a member or a string, the ways a read
/// of the method is written.
fn spells_pipe_to(ast: &Ast) -> bool {
    use super::super::Expr;
    ast.exprs.iter().any(|e| match e {
        Expr::Member { name, .. } | Expr::OptChain { name, .. } => name == "pipeTo",
        Expr::String(s) => s == "pipeTo",
        _ => false,
    })
}

/// The name an injected class is declared as.
struct Binding {
    class: &'static str,
    /// The program declares the name itself.
    own: bool,
}

impl Binding {
    fn of(ast: &Ast, name: &'static str, hidden: &'static str) -> Binding {
        let own = toplevel_binds(ast, name) || super::declares_class(ast, name);
        Binding {
            class: if own { hidden } else { name },
            own,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> (Vec<&'static str>, Ast) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let classes = inject(&mut ast, None);
        (classes, ast)
    }

    #[test]
    fn a_read_of_one_readable_name_brings_the_group() {
        for src in [
            "const r = new ReadableStream();\nconsole.log(r.locked);\n",
            "console.log(typeof ReadableStreamDefaultReader);\n",
            "console.log(globalThis.ReadableStreamDefaultController);\n",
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
        crate::ast::inject_web_globals(&mut ast);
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
        super::wants_signal(&ast)
    }

    #[test]
    fn a_writable_program_that_spells_signal_wants_the_abort_classes() {
        for src in [
            "new WritableStream({ start(c: any) { console.log(c.signal); } });\n",
            "new WritableStream({ start(c: any) { console.log(c?.signal); } });\n",
            "new WritableStream({ start({ signal }: any) { console.log(signal); } });\n",
            "new WritableStream({ start(c: any) { console.log(\"signal\" in c); } });\n",
            "console.log(globalThis.WritableStreamDefaultController, \"signal\");\n",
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
    fn a_declaration_of_one_name_hides_the_injected_class() {
        let src = "class ReadableStream {}\nconsole.log(new ReadableStream(), typeof ReadableStreamDefaultReader);\n";
        let (classes, ast) = injected(src);
        assert!(classes.contains(&"__ReadableStream"));
        assert!(toplevel_binds(&ast, "__ReadableStream"));
        assert!(toplevel_binds(&ast, "ReadableStreamDefaultReader"));
    }
}
