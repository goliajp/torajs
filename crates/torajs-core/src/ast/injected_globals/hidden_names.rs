//! The name each injected platform class is declared as where the
//! program declares the global name itself (a class anywhere, or a
//! top-level binding the earlier renaming of shadowing bindings kept):
//! the program keeps its own binding, the injected class takes the
//! hidden name, and the global object still holds the injected class
//! under the global name ([`super::with_global_binding`]).

use super::super::{Ast, toplevel_binds};

/// (global name, hidden name)
const HIDDEN: [(&str, &str); 34] = [
    ("ReadableStream", "__ReadableStream"),
    (
        "ReadableStreamDefaultReader",
        "__ReadableStreamDefaultReader",
    ),
    (
        "ReadableStreamDefaultController",
        "__ReadableStreamDefaultController",
    ),
    ("WritableStream", "__WritableStream"),
    (
        "WritableStreamDefaultWriter",
        "__WritableStreamDefaultWriter",
    ),
    (
        "WritableStreamDefaultController",
        "__WritableStreamDefaultController",
    ),
    ("TransformStream", "__TransformStream"),
    (
        "TransformStreamDefaultController",
        "__TransformStreamDefaultController",
    ),
    ("TextEncoderStream", "__TextEncoderStream"),
    ("TextDecoderStream", "__TextDecoderStream"),
    ("CompressionStream", "__CompressionStream"),
    ("DecompressionStream", "__DecompressionStream"),
    ("CountQueuingStrategy", "__CountQueuingStrategy"),
    ("ByteLengthQueuingStrategy", "__ByteLengthQueuingStrategy"),
    ("Event", "__Event"),
    ("EventTarget", "__EventTarget"),
    ("AbortSignal", "__AbortSignal"),
    ("AbortController", "__AbortController"),
    ("CustomEvent", "__CustomEvent"),
    ("ErrorEvent", "__ErrorEvent"),
    ("PromiseRejectionEvent", "__PromiseRejectionEvent"),
    ("MessageEvent", "__MessageEvent"),
    ("MessagePort", "__MessagePort"),
    ("MessageChannel", "__MessageChannel"),
    ("Blob", "__Blob"),
    ("File", "__File"),
    ("PerformanceEntry", "__PerformanceEntry"),
    ("PerformanceMark", "__PerformanceMark"),
    ("PerformanceMeasure", "__PerformanceMeasure"),
    ("Headers", "__Headers"),
    ("Request", "__Request"),
    ("URLPattern", "__URLPattern"),
    ("FormData", "__FormData"),
    ("DOMException", "__DOMException"),
];

/// The hidden name of the injected class for the global `name`.
fn hidden(name: &str) -> &'static str {
    (HIDDEN.iter().find(|(g, _)| *g == name))
        .map(|(_, h)| *h)
        .expect("an injected class with a hidden name is listed")
}

/// The global name whose injected class takes the hidden name `name`.
pub(super) fn global_of(name: &str) -> Option<&'static str> {
    (HIDDEN.iter().find(|(_, h)| *h == name)).map(|(g, _)| *g)
}

/// The name an injected class is declared as.
pub(super) struct Binding {
    /// The global name.
    pub(super) name: &'static str,
    pub(super) class: &'static str,
    /// The program declares the name itself.
    pub(super) own: bool,
}

impl Binding {
    pub(super) fn of(ast: &Ast, name: &'static str) -> Binding {
        let own = toplevel_binds(ast, name) || super::declares_class(ast, name);
        Binding {
            name,
            class: if own { hidden(name) } else { name },
            own,
        }
    }

    /// The hidden name of the global `name`, whatever a program
    /// declares: a unit compiled apart from every program takes it, so
    /// none of its symbols meets a program's class of the global name.
    pub(super) fn hidden(name: &'static str) -> Binding {
        Binding {
            name,
            class: hidden(name),
            own: true,
        }
    }

    /// The binding when the program reads the class: free under the
    /// name it is declared as, or through the global object under the
    /// global name. Where the program does not declare the name, this is
    /// [`super::read_free`] of it.
    pub(super) fn read(ast: &Ast, name: &'static str) -> Option<Binding> {
        let b = Binding::of(ast, name);
        let read = super::read_free(ast, b.class) || super::reads_through_global_object(ast, name);
        read.then_some(b)
    }

    /// `src`, followed by the statement that defines the class on the
    /// global object under its global name, when it goes there.
    pub(super) fn on_global(&self, ast: &Ast, src: &str) -> String {
        super::with_global_binding(ast, src, self.name, self.class, self.own)
    }
}

#[cfg(test)]
mod tests {
    use super::HIDDEN;

    #[test]
    fn each_hidden_name_is_the_global_name_under_the_prefix() {
        for (g, h) in HIDDEN {
            assert_eq!(h.strip_prefix("__"), Some(g));
        }
        let mut names: Vec<&str> = HIDDEN.iter().map(|(g, _)| *g).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), HIDDEN.len());
    }
}
