//! The `TextDecoder` class a program gets, by what the compiler can
//! read of the labels it is constructed with (Encoding §8.2):
//!
//! - every construction names UTF-8 by a string literal, or no label
//!   (or names an encoding the constructor rejects): the UTF-8 class,
//!   which links no other decoder and no label table;
//! - every construction has a string literal label: a class that
//!   compares the label against those literals and calls the decode
//!   kernel of each encoding they name, so only those encodings'
//!   decoders and indexes are linked;
//! - otherwise (a label read at run time, the class used as a value,
//!   reached through the global object or the `util` module, or a
//!   program with a form that can hand out the class without naming
//!   it, see [`hands_out_class`]): a class that looks the label up in
//!   the standard's table at run time and decodes through the kernel
//!   that links every decoder.
//!
//! The constructor rejects the replacement encoding (§8.2 step 2) and
//! accepts every other encoding of the standard.

use std::borrow::Cow;

use torajs_encoding::Encoding;

use crate::ast::{Ast, Expr};
use crate::ssa_lower_call_class_synth::text_codec::{DECODE, decode_kernel, has_kernel};

macro_rules! fields {
    () => {
        r#"{
  #encoding: string = "utf-8";
  #fatal: boolean;
  #ignoreBOM: boolean;
"#
    };
}

macro_rules! ctor_sig {
    () => {
        r#"  constructor(label: string = "utf-8", options?: any) {
"#
    };
}

macro_rules! ctor_opts {
    () => {
        r#"    if (options != null && typeof options !== "object" && typeof options !== "function") {
      throw new TypeError("The \"options\" argument must be of type object.");
    }
    this.#fatal = options != null && options.fatal ? true : false;
    this.#ignoreBOM = options != null && options.ignoreBOM ? true : false;
"#
    };
}

macro_rules! reject {
    () => {
        r#"throw new RangeError("Unsupported encoding label \"" + label + "\"");"#
    };
}

macro_rules! decode_head {
    () => {
        r#"  decode(input?: any, options?: any): string {
    const stream: boolean = options != null && options.stream ? true : false;
    const flags: number = (this.#fatal ? 1 : 0) + (this.#ignoreBOM ? 2 : 0) + (stream ? 4 : 0);
"#
    };
}

macro_rules! tail {
    () => {
        r#"  get encoding(): string {
    return this.#encoding;
  }
  get fatal(): boolean {
    return this.#fatal;
  }
  get ignoreBOM(): boolean {
    return this.#ignoreBOM;
  }
  static {
    for (const n of ["decode", "encoding", "fatal", "ignoreBOM"]) {
      Object.defineProperty(TextDecoder.prototype, n, { enumerable: true });
    }
    Object.defineProperty(TextDecoder.prototype, Symbol.toStringTag, {
      value: "TextDecoder",
      configurable: true,
    });
  }
}"#
    };
}

macro_rules! utf8_fields {
    () => {
        "  #state: any = new Uint8Array(6);\n"
    };
}

macro_rules! utf8_ctor {
    () => {
        concat!(
            "    if (!__torajs_text_label_is_utf8(label)) {\n      ",
            reject!(),
            "\n    }\n"
        )
    };
}

macro_rules! utf8_decode {
    () => {
        "    return __torajs_text_decode(input, this.#state, flags);\n"
    };
}

/// The class body of a program whose decoders are all UTF-8.
pub(super) const UTF8: &str = concat!(
    fields!(),
    utf8_fields!(),
    ctor_sig!(),
    ctor_opts!(),
    utf8_ctor!(),
    "  }\n",
    decode_head!(),
    utf8_decode!(),
    "  }\n",
    tail!(),
);

/// What of a decoder class follows from its labels: the fields past the
/// attributes', the label steps before the options are read and after,
/// and the decode dispatch, which reads only `input`, `flags` and the
/// instance's `#state` and `#kind`.
struct Parts {
    fields: &'static str,
    pre: &'static str,
    ctor: Cow<'static, str>,
    decode: Cow<'static, str>,
}

/// The parts for `labels`.
fn parts(labels: &Labels) -> Parts {
    match labels {
        Labels::Utf8 => Parts {
            fields: utf8_fields!(),
            pre: "",
            ctor: Cow::Borrowed(utf8_ctor!()),
            decode: Cow::Borrowed(utf8_decode!()),
        },
        Labels::Literal(found) => literal(found),
        Labels::Runtime => runtime(),
    }
}

/// A label read at run time converts to a string once, before the
/// options are read (WebIDL converts the arguments in order); the
/// template literal is ToString, so a Symbol label is a TypeError. A
/// literal or omitted label is a string already.
const LABEL_FIRST: &str = "    label = `${label}`;\n";

/// The constructor of a `TextDecoder` accepts the encoding.
fn accepted(e: Encoding) -> bool {
    e == Encoding::Utf8 || has_kernel(e)
}

/// What the compiler reads of a program's labels.
#[derive(Debug, PartialEq)]
pub(super) enum Labels {
    /// UTF-8 alone.
    Utf8,
    /// Each string literal a construction passes that names an accepted
    /// encoding, with that encoding.
    Literal(Vec<(String, Encoding)>),
    /// Some label is read at run time.
    Runtime,
}

/// The labels of every construction of the free name `name`, where
/// `hidden_observed` says the `util` module's binding can hand the class
/// out.
pub(super) fn labels(ast: &Ast, name: &str, hidden_observed: bool) -> Labels {
    // code compiled at run time may construct the class with any label
    if hidden_observed || ast.compiles_strings {
        return Labels::Runtime;
    }
    const GLOBAL: &str = "globalThis";
    let member_objs: std::collections::HashSet<_> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Member { obj, .. } => Some(*obj),
            _ => None,
        })
        .collect();
    let sloppy = ast.program_is_sloppy();
    let mut found: Vec<(String, Encoding)> = Vec::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        if hands_out_class(e, sloppy) {
            return Labels::Runtime;
        }
        let label = match e {
            Expr::Ident(n) if n == GLOBAL => {
                // the global object as a value can be asked for the class
                if !member_objs.contains(&crate::ast::ExprId(i as u32)) {
                    return Labels::Runtime;
                }
                continue;
            }
            Expr::Ident(n) | Expr::Member { name: n, .. } if n == name => return Labels::Runtime,
            Expr::String(s) if *s == name => return Labels::Runtime,
            Expr::New {
                class_name, args, ..
            } if class_name == name => match args.first() {
                None => continue,
                Some(&a) => match ast.get_expr(a) {
                    Expr::String(s) => s.as_bytes(),
                    _ => return Labels::Runtime,
                },
            },
            _ => continue,
        };
        let Some(e) = Encoding::for_label(label).filter(|&e| accepted(e)) else {
            continue;
        };
        // an accepted label is ASCII
        let label = String::from_utf8_lossy(label).into_owned();
        if !found.iter().any(|(l, _)| *l == label) {
            found.push((label, e));
        }
    }
    if found.iter().all(|&(_, e)| e == Encoding::Utf8) {
        Labels::Utf8
    } else {
        Labels::Literal(found)
    }
}

/// `e` can reach a constructor or the global object without spelling
/// the class's name, so a construction with a label read at run time
/// may hide behind it: a read of an instance's `constructor` or
/// `__proto__` (by name or by a literal key), `getPrototypeOf`, a
/// global object from a string of code (`Function`, indirect `eval`),
/// `this` where a sloppy call can bind it to the global object, and
/// the global object's own `globalThis` property.
fn hands_out_class(e: &Expr, sloppy: bool) -> bool {
    const NAMES: [&str; 4] = ["constructor", "__proto__", "getPrototypeOf", "globalThis"];
    match e {
        Expr::Member { name: n, .. } | Expr::OptChain { name: n, .. } => {
            NAMES.contains(&n.as_str())
        }
        Expr::String(s) => NAMES[..2].iter().any(|n| *s == *n),
        Expr::Ident(n) => n == "getPrototypeOf" || crate::ast::dynamic_code::names_code_global(n),
        Expr::This => sloppy,
        _ => false,
    }
}

/// The class body for `labels`.
pub(super) fn body(labels: &Labels) -> Cow<'static, str> {
    match labels {
        Labels::Utf8 => Cow::Borrowed(UTF8),
        _ => Cow::Owned(class_body(&parts(labels))),
    }
}

/// The `TextDecoder` class body around `p`.
fn class_body(p: &Parts) -> String {
    [
        fields!(),
        p.fields,
        ctor_sig!(),
        p.pre,
        ctor_opts!(),
        &p.ctor,
        "  }\n",
        decode_head!(),
        &p.decode,
        "  }\n",
        tail!(),
    ]
    .concat()
}

/// A `TextDecoderStream` class body for `labels`, from its opening brace
/// through its constructor's label and option steps, with `fields` past
/// the decoder's; it ends declaring `dec`, the decode dispatch as a
/// function of `input` and `flags`, for the constructor to go on with.
pub(super) fn stream_head(labels: &Labels, fields: &str) -> String {
    let p = parts(labels);
    [
        fields!(),
        p.fields,
        fields,
        ctor_sig!(),
        p.pre,
        ctor_opts!(),
        &p.ctor,
        "    const dec = (input: any, n: number): string => {\n",
        // the closure's parameter can lower as a dynamic value, which a
        // kernel's number argument does not take without a conversion
        "    const flags: number = +n;\n",
        &p.decode,
        "    };\n",
    ]
    .concat()
}

/// The name `encoding` answers.
fn lower_name(e: Encoding) -> String {
    e.name().to_ascii_lowercase()
}

/// A JavaScript string literal of the ASCII `s`.
fn quoted(s: &str) -> String {
    let mut q = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => q.extend(['\\', c]),
            '\t' => q.push_str("\\t"),
            '\n' => q.push_str("\\n"),
            '\x0C' => q.push_str("\\f"),
            '\r' => q.push_str("\\r"),
            _ => q.push(c),
        }
    }
    q.push('"');
    q
}

/// The parts for the literal labels `found`: the decoder keeps its
/// encoding's ordinal in a field.
fn literal(found: &[(String, Encoding)]) -> Parts {
    let mut ctor = String::from("    const k: number = ");
    let utf8 = (String::from("utf-8"), Encoding::Utf8);
    for (l, e) in found.iter().chain([&utf8]) {
        ctor.push_str(&format!("label === {} ? {} : ", quoted(l), *e as u8));
    }
    ctor.push_str(concat!(
        "-1;\n    if (k < 0) {\n      ",
        reject!(),
        "\n    }\n"
    ));
    let mut kinds: Vec<Encoding> = (found.iter().map(|&(_, e)| e))
        .filter(|&e| e != Encoding::Utf8)
        .collect();
    kinds.sort();
    kinds.dedup();
    ctor.push_str("    this.#encoding = ");
    let mut decode = String::new();
    for e in &kinds {
        let k = *e as u8;
        ctor.push_str(&format!("k === {k} ? {} : ", quoted(&lower_name(*e))));
        decode.push_str(&format!(
            "    if (this.#kind === {k}) {{\n      return {}(input, this.#state, flags);\n    }}\n",
            decode_kernel(*e)
        ));
    }
    ctor.push_str("\"utf-8\";\n    this.#kind = k;\n");
    decode.push_str(&format!(
        "    return {DECODE}(input, this.#state, flags);\n"
    ));
    Parts {
        fields: "  #state: any = new Uint8Array(6);\n  #kind: number = 0;\n",
        pre: "",
        ctor: Cow::Owned(ctor),
        decode: Cow::Owned(decode),
    }
}

/// The parts for a label read at run time: the encoding's ordinal is
/// the state array's seventh byte, which the dispatch kernel reads.
fn runtime() -> Parts {
    let replacement = Encoding::Replacement as u8;
    let ctor = format!(
        "    const k: number = __torajs_text_label_index(label);\n    if (k < 0 || k === {replacement}) {{\n      {}\n    }}\n    this.#encoding = __torajs_text_encoding_name(label);\n    this.#state[6] = k;\n",
        reject!()
    );
    Parts {
        fields: "  #state: any = new Uint8Array(7);\n",
        pre: LABEL_FIRST,
        ctor: Cow::Owned(ctor),
        decode: Cow::Borrowed("    return __torajs_text_decode_kind(input, this.#state, flags);\n"),
    }
}

#[cfg(test)]
#[path = "decoder_tests.rs"]
mod tests;
