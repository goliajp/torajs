//! `MessageEvent`, `MessagePort` and `MessageChannel` (HTML §9.2.1,
//! §9.4) as injected TypeScript ([`super::message_src`]), spliced into
//! the event classes' source by [`super::inject_event`], since
//! `MessageEvent` extends `Event` and `MessagePort` extends
//! `EventTarget`.
//!
//! A free read of `MessageChannel` or `MessagePort` (or a read of
//! `globalThis.<name>`) brings all three, and with them the
//! `structuredClone` walk a posted message is copied with; a read of
//! `MessageEvent` alone brings only that class, whose `ports` and
//! `source` then accept no value. A program that declares one of the
//! names keeps its own, and the injected class takes a hidden binding
//! name.

use super::super::Ast;
use super::inject_event::Binding;
use super::message_src::{IS_PORT, MESSAGE_EVENT_SRC, NO_PORT, PORT_SRC};

pub(super) const CHANNEL: &str = "MessageChannel";
pub(super) const PORT: &str = "MessagePort";
pub(super) const EVENT: &str = "MessageEvent";

/// What a program that spells one of the names reads.
pub(super) struct Want {
    ports: bool,
}

impl Want {
    /// `None` when the program reads none of the names free.
    pub(super) fn of(ast: &Ast) -> Option<Want> {
        let read = |name: &str| super::read_free(ast, name);
        let ports = read(CHANNEL) || read(PORT);
        (ports || read(EVENT)).then_some(Want { ports })
    }

    /// The port classes are wanted, and so the `structuredClone` walk.
    pub(super) fn ports(&self) -> bool {
        self.ports
    }
}

/// The classes' source, `$E` / `$T` left for the event classes; their
/// bindings join `bindings`. Answers the name the `MessageChannel`
/// class is declared as when the port classes are injected, whose
/// instances `structuredClone` refuses (a port is an `EventTarget`).
pub(super) fn source(
    ast: &Ast,
    want: &Want,
    bindings: &mut Vec<Binding>,
) -> (String, Option<&'static str>) {
    let event = Binding::of(ast, EVENT, "__MessageEvent");
    let event_class = event.class;
    bindings.push(event);
    if !want.ports {
        let src = MESSAGE_EVENT_SRC.replace("$IS_PORT", NO_PORT);
        return (src.replace("$ME", event_class), None);
    }
    let port = Binding::of(ast, PORT, "__MessagePort");
    let channel = Binding::of(ast, CHANNEL, "__MessageChannel");
    let src = MESSAGE_EVENT_SRC.replace("$IS_PORT", IS_PORT) + PORT_SRC;
    let src = (src.replace("$ME", event_class))
        .replace("$MP", port.class)
        .replace("$MC", channel.class);
    let class = channel.class;
    bindings.push(port);
    bindings.push(channel);
    (src, Some(class))
}

#[cfg(test)]
mod tests {
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        super::super::inject_web_globals(&mut ast, types);
        ast
    }

    #[test]
    fn a_channel_brings_the_three_classes_and_the_clone_walk() {
        for src in [
            "const c = new MessageChannel();\nc.port1.postMessage(1);\n",
            "console.log(typeof MessagePort);\n",
            "console.log(typeof globalThis.MessageChannel);\n",
        ] {
            let ast = injected(src);
            for name in [
                "MessageChannel",
                "MessagePort",
                "MessageEvent",
                "Event",
                "EventTarget",
            ] {
                assert!(toplevel_binds(&ast, name), "{name} {src}");
            }
            assert!(toplevel_binds(&ast, "__sc_value"), "{src}");
            // the program reads no structuredClone, so it gets none
            assert!(!toplevel_binds(&ast, "structuredClone"), "{src}");
        }
    }

    #[test]
    fn the_event_alone_brings_no_port() {
        let ast = injected("console.log(new MessageEvent(\"x\").data);\n");
        assert!(toplevel_binds(&ast, "MessageEvent") && toplevel_binds(&ast, "Event"));
        assert!(!toplevel_binds(&ast, "MessagePort") && !toplevel_binds(&ast, "MessageChannel"));
        assert!(!toplevel_binds(&ast, "__sc_value"));
    }

    #[test]
    fn no_read_injects_nothing() {
        for src in [
            "console.log(1);\n",
            "const o = { MessageChannel: 1 };\nconsole.log(o.MessageChannel);\n",
            "function f(MessagePort: number) { return MessagePort; }\nconsole.log(f(1));\n",
        ] {
            let ast = injected(src);
            assert!(!toplevel_binds(&ast, "MessageEvent"), "{src}");
            assert!(!toplevel_binds(&ast, "EventTarget"), "{src}");
        }
    }

    #[test]
    fn a_declared_name_hides_the_injected_class() {
        let src = "class MessagePort { x = 1; }\nconsole.log(new MessagePort().x, new MessageChannel());\n";
        let ast = injected(src);
        assert!(toplevel_binds(&ast, "__MessagePort") && toplevel_binds(&ast, "MessageChannel"));
    }

    #[test]
    fn a_program_that_also_clones_gets_the_function() {
        let ast = injected("new MessageChannel();\nconsole.log(structuredClone(1));\n");
        assert!(toplevel_binds(&ast, "structuredClone"));
    }
}
