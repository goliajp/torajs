//! `Event` and `EventTarget` (DOM Standard §2) and `AbortSignal` and
//! `AbortController` (§3) as injected TypeScript ([`super::event_src`],
//! [`super::abort_src`]), and `CustomEvent` (§2.4).
//!
//! Injected by dependency closure for a program with a free read of
//! one of the names (or a read of `globalThis.<name>`): the event
//! classes refer to each other, so either brings both; either abort
//! class brings both abort classes and the event classes, since an
//! `AbortSignal` is an `EventTarget` that fires an `Event`. `CustomEvent`
//! brings the event classes it extends, and comes only with a read of
//! its own name. A program
//! that declares one of the names keeps its own, and the injected class
//! takes a hidden binding name. The classes throw their DOMExceptions
//! through the `DOMException` factory, so injecting them brings
//! `DOMException` too. Without the abort classes, the `signal` member of
//! addEventListener's options only accepts `undefined`. A read of a
//! name of the global object's event surface ([`super::global_events`])
//! brings the event classes, and the event kinds that surface fires,
//! with that surface after them.

use super::super::{Ast, toplevel_binds};
use super::abort_src::{ABORT_SRC, ABORT_TIMEOUT_SRC};
use super::event_kinds_src::{ERROR_SRC, REJECTION_SRC};
use super::event_src::{
    CUSTOM_SRC, EVENT_SRC, NO_SIGNAL_CHECK, SIGNAL_CHECK, SIGNAL_FOLLOW, SIGNAL_LISTENING,
};
use super::inject_message::Want;

pub(super) const EVENT: &str = "Event";
pub(super) const TARGET: &str = "EventTarget";
pub(super) const SIGNAL: &str = "AbortSignal";
pub(super) const CONTROLLER: &str = "AbortController";
pub(super) const CUSTOM: &str = "CustomEvent";
pub(super) const ERROR: &str = "ErrorEvent";
pub(super) const REJECTION: &str = "PromiseRejectionEvent";

/// Run only for a program that spells one of the names (the entry scan
/// of `injected_globals`); answers the names the injected classes are
/// declared as whose instances no other one's `instanceof` covers
/// (`Event`, `EventTarget`, and `AbortController` with the abort
/// classes; an `AbortSignal` is an `EventTarget`), none when nothing
/// was injected, and the name the `AbortSignal` class is declared as
/// when the abort classes were. `abort` asks for the abort classes
/// whatever the program reads (an injected `Request` needs them);
/// `message` brings the message classes ([`super::inject_message`]),
/// whose `MessageChannel` joins the answered names.
#[inline(never)]
pub(super) fn inject(
    ast: &mut Ast,
    abort: bool,
    message: Option<&Want>,
) -> (Vec<&'static str>, Option<&'static str>) {
    let free = free_reads(ast);
    let read = |name: &str| {
        super::reads_through_global_object(ast, name) || free.iter().any(|n| n == name)
    };
    let abort = abort || read(SIGNAL) || read(CONTROLLER);
    let global = super::global_events::Wanted::of(ast, read);
    let fires = |f: fn(&super::global_events::Wanted) -> bool| global.as_ref().is_some_and(f);
    let kinds = [
        (read(CUSTOM), CUSTOM, "__CustomEvent", CUSTOM_SRC),
        (
            read(ERROR) || fires(|g| g.error_event()),
            ERROR,
            "__ErrorEvent",
            ERROR_SRC,
        ),
        (
            read(REJECTION) || fires(|g| g.rejection_event()),
            REJECTION,
            "__PromiseRejectionEvent",
            REJECTION_SRC,
        ),
    ];
    let kind_read = kinds.iter().any(|k| k.0);
    let quiet = !abort && !kind_read && message.is_none();
    if quiet && !read(EVENT) && !read(TARGET) && global.is_none() {
        return (Vec::new(), None);
    }
    let mut bindings = vec![
        Binding::of(ast, EVENT, "__Event"),
        Binding::of(ast, TARGET, "__EventTarget"),
    ];
    let mut src = classes_src(ast, abort, &mut bindings);
    let (mut err, mut rej) = (None, None);
    for (_, name, hidden, kind_src) in kinds.into_iter().filter(|k| k.0) {
        let b = Binding::of(ast, name, hidden);
        src.push_str(&kind_src.replace("$V", b.class));
        match name {
            ERROR => err = Some(b.class),
            REJECTION => rej = Some(b.class),
            _ => {}
        }
        bindings.push(b);
    }
    let mut channel = None;
    if let Some(m) = message {
        let (message_src, class) = super::inject_message::source(ast, m, &mut bindings);
        src.push_str(&message_src);
        channel = class;
    }
    if let Some(g) = &global {
        src.push_str(&g.source(err, rej));
    }
    src = src
        .replace("$E", bindings[0].class)
        .replace("$T", bindings[1].class);
    for b in &bindings {
        if !b.own {
            src = super::with_global_property(ast, &src, b.class);
        }
    }
    super::parse_in_front(ast, &src, "Event");
    let mut roots = vec![bindings[0].class, bindings[1].class];
    if abort {
        roots.push(bindings[3].class);
    }
    roots.extend(channel);
    (roots, abort.then(|| bindings[2].class))
}

/// The event classes, with the abort classes when `abort` holds, whose
/// bindings join `bindings`.
fn classes_src(ast: &Ast, abort: bool, bindings: &mut Vec<Binding>) -> String {
    if !abort {
        return EVENT_SRC
            .replace("$SIGNAL_CHECK", NO_SIGNAL_CHECK)
            .replace("$SIGNAL_FOLLOW", "")
            .replace("$SIGNAL_LISTENING", "");
    }
    bindings.push(Binding::of(ast, SIGNAL, "__AbortSignal"));
    bindings.push(Binding::of(ast, CONTROLLER, "__AbortController"));
    let events = EVENT_SRC.replace("$SIGNAL_CHECK", SIGNAL_CHECK);
    let events = events.replace("$SIGNAL_FOLLOW", SIGNAL_FOLLOW);
    let events = events.replace("$SIGNAL_LISTENING", SIGNAL_LISTENING);
    let timeout = if spells_timeout(ast) {
        ABORT_TIMEOUT_SRC
    } else {
        ""
    };
    (events + &ABORT_SRC.replace("$ABORT_TIMEOUT", timeout))
        .replace("$S", bindings[2].class)
        .replace("$C", bindings[3].class)
}

/// The name an injected class is declared as.
pub(super) struct Binding {
    pub(super) class: &'static str,
    /// The program declares the name itself.
    own: bool,
}

impl Binding {
    pub(super) fn of(ast: &Ast, name: &'static str, hidden: &'static str) -> Binding {
        let own = toplevel_binds(ast, name) || super::declares_class(ast, name);
        Binding {
            class: if own { hidden } else { name },
            own,
        }
    }
}

/// The program spells `timeout` as a member or a string, the ways a
/// read of `AbortSignal.timeout` is written.
fn spells_timeout(ast: &Ast) -> bool {
    use super::super::Expr;
    ast.exprs.iter().any(|e| match e {
        Expr::Member { name, .. } | Expr::OptChain { name, .. } => name == "timeout",
        Expr::String(s) => s == "timeout",
        _ => false,
    })
}

/// Every name some read resolves past every scope of the program.
fn free_reads(ast: &Ast) -> Vec<String> {
    super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts)
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> (bool, Ast) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let done = !inject(&mut ast, false, None).0.is_empty();
        (done, ast)
    }

    #[test]
    fn a_free_read_of_either_name_brings_both() {
        for src in [
            "console.log(new Event(\"x\").type);\n",
            "const t = new EventTarget();\nconsole.log(t);\n",
        ] {
            let (done, ast) = injected(src);
            assert!(done, "{src}");
            assert!(toplevel_binds(&ast, "Event") && toplevel_binds(&ast, "EventTarget"));
        }
    }

    #[test]
    fn no_free_read_injects_nothing() {
        for src in [
            "console.log(1);\n",
            "function f(Event: number) { return Event; }\nconsole.log(f(1));\n",
        ] {
            assert!(!injected(src).0, "{src}");
        }
    }

    #[test]
    fn the_timeout_comes_only_with_its_name() {
        let arms_timer = |ast: &Ast| {
            ast.exprs
                .iter()
                .any(|e| matches!(e, crate::ast::Expr::Ident(n) if n == "setTimeout"))
        };
        let (_, ast) = injected("const c = new AbortController();\nc.abort();\n");
        assert!(!arms_timer(&ast));
        for src in [
            "const s = AbortSignal.timeout(5);\nconsole.log(s.aborted);\n",
            "const k = \"timeout\";\nconsole.log((AbortSignal as any)[k]);\n",
        ] {
            let (_, ast) = injected(src);
            assert!(arms_timer(&ast), "{src}");
        }
    }

    #[test]
    fn an_abort_class_brings_the_event_classes() {
        let (done, ast) = injected("const c = new AbortController();\nc.abort();\n");
        assert!(done);
        for name in ["Event", "EventTarget", "AbortSignal", "AbortController"] {
            assert!(toplevel_binds(&ast, name), "{name}");
        }
        let (done, ast) = injected("console.log(new Event(\"x\"));\n");
        assert!(done && !toplevel_binds(&ast, "AbortSignal"));
    }

    #[test]
    fn custom_event_comes_only_with_its_name() {
        let (done, ast) = injected("console.log(new CustomEvent(\"x\").detail);\n");
        assert!(done && toplevel_binds(&ast, "CustomEvent") && toplevel_binds(&ast, "Event"));
        let (done, ast) = injected("console.log(new Event(\"x\"));\n");
        assert!(done && !toplevel_binds(&ast, "CustomEvent"));
        // a program's own class is no read of the global
        let own = "class CustomEvent {}\nconsole.log(new CustomEvent(), new Event(\"x\"));\n";
        let (done, ast) = injected(own);
        assert!(done && !toplevel_binds(&ast, "__CustomEvent"));
    }

    #[test]
    fn a_declaration_of_one_name_hides_the_injected_class() {
        let src = "class Event { x = 1; }\nconsole.log(new Event().x, new EventTarget());\n";
        let (done, ast) = injected(src);
        assert!(done);
        assert!(toplevel_binds(&ast, "__Event") && toplevel_binds(&ast, "EventTarget"));
    }
}
