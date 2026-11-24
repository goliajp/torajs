//! The class names the streams injection declares, and which of them a
//! program spells in a type position. A name the program writes only
//! in an annotation is never a free read, yet the checker resolves the
//! annotation against the injected class, so the injection must hear of
//! it; the hoist's walk meets every annotation once, which is where
//! they are noted.

use super::env::Env;
use crate::ast::scalar_alias_spell::type_words;

/// Every name contains this, so an annotation without it names none of
/// them and costs one substring search.
const MARK: &str = "Str";

/// One list of the names: their constants, the entry scan's
/// `spelled`, and the bit each takes in [`StreamTypeNames`].
macro_rules! stream_names {
    ($($konst:ident = $name:literal),+ $(,)?) => {
        $(pub(crate) const $konst: &str = $name;)+

        const NAMES: &[&str] = &[$($konst),+];

        /// One of the names the streams injection declares. The entry
        /// scan of `injected_globals` asks this of every name it sees,
        /// which is the only cost a program without streams pays.
        pub(crate) fn spelled(n: &str) -> bool {
            matches!(n, $($konst)|+)
        }
    };
}

stream_names! {
    R_STREAM = "ReadableStream",
    R_READER = "ReadableStreamDefaultReader",
    R_CTL = "ReadableStreamDefaultController",
    W_STREAM = "WritableStream",
    W_WRITER = "WritableStreamDefaultWriter",
    W_CTL = "WritableStreamDefaultController",
    T_STREAM = "TransformStream",
    T_CTL = "TransformStreamDefaultController",
    COUNT = "CountQueuingStrategy",
    BYTE = "ByteLengthQueuingStrategy",
    T_ENC = "TextEncoderStream",
    T_DEC = "TextDecoderStream",
    CS = "CompressionStream",
    DS = "DecompressionStream",
}

fn bit(w: &str) -> u16 {
    NAMES.iter().position(|n| *n == w).map_or(0, |i| 1 << i)
}

/// The stream class names a program spells in a type position, where
/// they mean the injected class: not where a type parameter or a class
/// or type declaration in scope takes the name.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct StreamTypeNames(u16);

impl StreamTypeNames {
    pub(crate) fn any(self) -> bool {
        self.0 != 0
    }

    pub(crate) fn has(self, name: &str) -> bool {
        self.0 & bit(name) != 0
    }

    /// The names `ann`, as `env` spells it, adds.
    pub(super) fn of(ann: &str, env: &Env) -> StreamTypeNames {
        if !ann.contains(MARK) {
            return StreamTypeNames(0);
        }
        let bits = type_words(ann)
            .filter(|w| !env.is_tparam(w) && !env.defaults.contains_key(*w))
            .fold(0, |b, w| b | bit(w));
        StreamTypeNames(bits)
    }

    pub(super) fn with(self, other: StreamTypeNames) -> StreamTypeNames {
        StreamTypeNames(self.0 | other.0)
    }

    /// These names and `name`, when it is one of them.
    pub(crate) fn with_name(self, name: &str) -> StreamTypeNames {
        StreamTypeNames(self.0 | bit(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lexer, parser};

    #[test]
    fn every_name_holds_the_mark_and_is_spelled() {
        assert_eq!(NAMES.len(), 14);
        for n in NAMES.iter().copied() {
            assert!(n.contains(MARK), "{n}");
            assert!(spelled(n), "{n}");
        }
        assert!(!spelled("string"));
    }

    fn names(src: &str) -> StreamTypeNames {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast = parser::parse(src, &tokens).expect("parses");
        crate::ast::resolve_type_decls(&mut ast).expect("type decls")
    }

    #[test]
    fn every_position_an_annotation_takes_notes_its_name() {
        for (src, name) in [
            ("let r: ReadableStream | null = null;\n", R_STREAM),
            (
                "function f(x: WritableStreamDefaultWriter): void {}\n",
                W_WRITER,
            ),
            (
                "function f(): CountQueuingStrategy | null { return null; }\n",
                COUNT,
            ),
            ("const f = (x: TextEncoderStream | null) => x;\n", T_ENC),
            (
                "class A { m(x: ReadableStreamDefaultReader): void {} }\n",
                R_READER,
            ),
            (
                "class A { s: WritableStreamDefaultController | null = null; }\n",
                W_CTL,
            ),
            (
                "class A { static s: TransformStreamDefaultController | null = null; }\n",
                T_CTL,
            ),
            ("const e = null as TextDecoderStream | null;\n", T_DEC),
            ("const m = new Map<string, CompressionStream>();\n", CS),
            ("type P = { d: DecompressionStream | null };\n", DS),
            (
                "interface H { c: ByteLengthQueuingStrategy | null }\n",
                BYTE,
            ),
            (
                "for (const x: ReadableStreamDefaultController of []) {}\n",
                R_CTL,
            ),
            (
                "function f(): void { let w: WritableStream | null = null; }\n",
                W_STREAM,
            ),
            (
                "class Box<T> { v: T | null = null; }\nclass D extends Box<TransformStream> {}\n",
                T_STREAM,
            ),
            // a default comes in where a reference omits the argument
            (
                "type Box<T = ReadableStream> = { v: T | null };\nlet b: Box | null = null;\n",
                R_STREAM,
            ),
        ] {
            let got = names(src);
            assert!(got.has(name), "{src}");
            assert_eq!(got, StreamTypeNames(bit(name)), "{src}");
        }
    }

    #[test]
    fn a_name_the_program_takes_for_itself_is_not_noted() {
        for src in [
            "type TransformStream = number;\nlet t: TransformStream = 1;\n",
            "type ReadableStream = { n: number };\nconst r: ReadableStream = { n: 1 };\n",
            "interface WritableStream { n: number }\nlet w: WritableStream | null = null;\n",
            "class ReadableStream {}\nlet r: ReadableStream | null = null;\n",
            "function f<ReadableStream>(x: ReadableStream): ReadableStream { return x; }\n",
            "function f(): void { type ReadableStream = number; const x: ReadableStream = 1; }\n",
            "function g(): void { class TransformStream {} const t: TransformStream = new TransformStream(); }\n",
            "let o: { ReadableStream: number } = { ReadableStream: 1 };\n",
            "let y: typeof ReadableStream | null = null;\n",
            "let s: string = \"ReadableStream\";\n",
            "type Box<T = ReadableStream> = { v: T | null };\nlet b: Box<number> | null = null;\n",
        ] {
            assert!(!names(src).any(), "{src}");
        }
    }

    #[test]
    fn an_outer_annotation_is_noted_beside_a_shadowing_scope() {
        let src = "let r: ReadableStream | null = null;\nfunction f(): void { type ReadableStream = number; const x: ReadableStream = 1; }\n";
        assert_eq!(names(src), StreamTypeNames(bit(R_STREAM)));
    }

    #[test]
    fn a_program_with_a_type_query_keeps_its_names() {
        let src = "let a = 1;\nlet b: typeof a = 1;\nlet r: WritableStream | null = null;\n";
        assert_eq!(names(src), StreamTypeNames(bit(W_STREAM)));
    }
}
