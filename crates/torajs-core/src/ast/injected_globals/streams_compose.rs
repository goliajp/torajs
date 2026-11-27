//! Which stream classes the injection splices ([`Want`]) and the source
//! they are spliced from ([`compose`]): one decides, the other writes,
//! so a reading of the program and any other caller that names the
//! classes splice the same source for the same answer.

use super::super::scoped_type_decls::stream_names::{
    BYTE, COUNT, R_CTL, R_READER, R_STREAM, T_CTL, T_STREAM, W_CTL, W_STREAM, W_WRITER,
};
use super::super::{Ast, StreamTypeNames};
use super::hidden_names::Binding;
use super::inject_streams::{Pipes, pipe_src, spells_pipes};
use super::streams_queue_src::{BYTE_SRC, COUNT_SRC, QUEUE_SRC};
use super::streams_readable_api_src::READABLE_SRC;
use super::streams_readable_src::READABLE_OPS_SRC;
use super::streams_transform_src as ts;
use super::streams_writable_api_src::{WRITABLE_SRC, WS_SIGNAL_GET_SRC};
use super::streams_writable_src::{WRITABLE_OPS_SRC, WS_ABORT_SIGNAL_SRC};
use super::transform_kinds::{self as kinds, Kinds};

/// The groups and classes the injection splices.
pub(super) struct Want {
    /// The transform group; it brings the readable and the writable
    /// group for its two sides.
    transform: bool,
    readable: bool,
    writable: bool,
    count: bool,
    byte: bool,
    /// The classes set up over the transform group.
    set_up: Kinds,
    /// The transform group's two public classes.
    public: bool,
    /// The pipe methods of the readable class.
    pipes: Pipes,
    /// The name the abort signal class is declared as, when the
    /// writable controller follows one.
    signal: Option<&'static str>,
    /// Every class takes its hidden name, whatever the program declares.
    hidden: bool,
}

impl Want {
    /// What the program reads: a free read of a name, a read through the
    /// global object, or the name in a type position (`types`); `None`
    /// when it reads no stream class at all.
    pub(super) fn of_program(
        ast: &Ast,
        signal: Option<&'static str>,
        types: StreamTypeNames,
    ) -> Option<Want> {
        let free = super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts);
        let read = |name: &str| {
            types.has(name)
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
            return None;
        }
        let pipes = if readable {
            spells_pipes(ast)
        } else {
            Pipes::NONE
        };
        // a set-up stream never hands out its controller, so only a
        // program that names the classes, as a value or a type, or can
        // reach them through the global object, gets them
        let public =
            transform && (read(T_STREAM) || read(T_CTL) || super::global_reach::reaches(ast));
        Some(Want {
            transform,
            readable,
            writable,
            count,
            byte,
            set_up,
            public,
            pipes,
            signal,
            hidden: false,
        })
    }

    /// Every class the streams unit holds, by its hidden name: all of
    /// them but `TextDecoderStream`, both pipe methods, no abort signal.
    pub(super) fn unit() -> Want {
        Want {
            transform: true,
            readable: true,
            writable: true,
            count: true,
            byte: true,
            set_up: Kinds::unit(),
            public: true,
            pipes: Pipes {
                to: true,
                through: true,
            },
            signal: None,
            hidden: true,
        }
    }

    /// The name the class of the global `name` is declared as.
    fn bind(&self, ast: &Ast, name: &'static str) -> Binding {
        if self.hidden {
            Binding::hidden(name)
        } else {
            Binding::of(ast, name)
        }
    }
}

/// The source of the classes `want` names, and their bindings in the
/// order the source declares them.
pub(super) fn compose(ast: &Ast, want: &Want) -> (String, Vec<Binding>) {
    let bind = |name: &'static str| want.bind(ast, name);
    let mut out = Spliced::default();
    if want.transform {
        out.src.push_str(ts::TS_DIRECT_DECL);
    }
    if want.readable || want.writable {
        let queue = (QUEUE_SRC.replace("$TS_DIRECT1", want.direct(ts::TS_DIRECT1_SRC)))
            .replace("$TS_DIRECT0", want.direct(ts::TS_DIRECT0_SRC));
        out.src.push_str(&queue);
    }
    let w_stream = want.writable.then(|| bind(W_STREAM));
    let r_stream = want.readable.then(|| bind(R_STREAM));
    let (pipe_method, pipe_ops) = match Some(want.pipes).filter(|p| p.to || p.through) {
        Some(p) => pipe_src(w_stream.as_ref().map(|b| b.class), want.signal, p),
        None => (String::new(), String::new()),
    };
    let sides = (r_stream.as_ref().map(|b| b.class)).zip(w_stream.as_ref().map(|b| b.class));
    if let Some(s) = r_stream {
        out.readable(s, &pipe_method, &bind);
    }
    if let Some(s) = w_stream {
        out.writable(want, s, &bind);
    }
    if let Some((rs, ws)) = sides.filter(|_| want.transform) {
        out.transform(ast, want, (rs, ws), &bind);
    }
    out.src.push_str(&pipe_ops);
    for (on, name, kind_src, slot) in [
        (want.count, COUNT, COUNT_SRC, "$COUNTQ"),
        (want.byte, BYTE, BYTE_SRC, "$BYTEQ"),
    ] {
        if on {
            let b = bind(name);
            out.src.push_str(&kind_src.replace(slot, b.class));
            out.classes.push(b);
        }
    }
    (out.src, out.classes)
}

impl Want {
    /// `s` when the transform group is spliced: the direct calls the
    /// other groups make into it.
    fn direct(&self, s: &'static str) -> &'static str {
        if self.transform { s } else { "" }
    }
}

/// The source spliced so far, and the bindings of its classes.
#[derive(Default)]
struct Spliced {
    src: String,
    classes: Vec<Binding>,
}

impl Spliced {
    /// The readable group, its stream class bound as `s`.
    fn readable(&mut self, s: Binding, pipe_method: &str, bind: &dyn Fn(&'static str) -> Binding) {
        let r = bind(R_READER);
        let c = bind(R_CTL);
        self.src.push_str(READABLE_OPS_SRC);
        let api = (READABLE_SRC.replace("$PIPE", pipe_method))
            .replace("$RSTREAM", s.class)
            .replace("$RREADER", r.class)
            .replace("$RCTL", c.class);
        self.src.push_str(&api);
        self.classes.extend([s, r, c]);
    }

    /// The writable group, its stream class bound as `s`.
    fn writable(&mut self, want: &Want, s: Binding, bind: &dyn Fn(&'static str) -> Binding) {
        let w = bind(W_WRITER);
        let c = bind(W_CTL);
        let (abort, get) = match want.signal {
            Some(sig) => (
                WS_ABORT_SIGNAL_SRC.replace("$S", sig),
                WS_SIGNAL_GET_SRC.replace("$S", sig),
            ),
            None => (String::new(), String::new()),
        };
        let ops = (WRITABLE_OPS_SRC.replace("$WS_ABORT_SIGNAL", &abort))
            .replace("$TS_DIRECT_W", want.direct(ts::TS_DIRECT_W_SRC));
        self.src.push_str(&ops);
        let api = (WRITABLE_SRC.replace("$WS_SIGNAL_GET", &get))
            .replace("$WSTREAM", s.class)
            .replace("$WWRITER", w.class)
            .replace("$WCTL", c.class);
        self.src.push_str(&api);
        self.classes.extend([s, w, c]);
    }

    /// The transform group over the sides declared as `rs` and `ws`,
    /// and the classes set up over it.
    fn transform(
        &mut self,
        ast: &Ast,
        want: &Want,
        (rs, ws): (&str, &str),
        bind: &dyn Fn(&'static str) -> Binding,
    ) {
        self.src
            .push_str(&(ts::TRANSFORM_OPS_SRC.replace("$RSTREAM", rs)).replace("$WSTREAM", ws));
        let mut ctl = None;
        if want.public {
            let t = bind(T_STREAM);
            let c = bind(T_CTL);
            let api = (ts::TRANSFORM_API_SRC.replace("$TSTREAM", t.class))
                .replace("$TCTL", c.class)
                .replace("$RSTREAM", rs)
                .replace("$WSTREAM", ws);
            self.src.push_str(&api);
            ctl = Some(c.class);
            self.classes.extend([t, c]);
        }
        let (set_up_src, set_up_classes) =
            kinds::transform_kinds(ast, want.set_up, ctl, (rs, ws), bind);
        self.src.push_str(&set_up_src);
        self.classes.extend(set_up_classes);
    }
}
