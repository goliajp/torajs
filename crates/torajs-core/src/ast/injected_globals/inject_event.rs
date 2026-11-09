//! `Event` and `EventTarget` (DOM Standard §2) as injected TypeScript
//! ([`super::event_src`]).
//!
//! Injected for a program with a free read of either name (or a read
//! of `globalThis.<name>`); the two classes refer to each other, so
//! they come together. A program that declares one of the names keeps
//! its own, and the injected class takes a hidden binding name. Each
//! class throws its `InvalidStateError` through the `DOMException`
//! factory, so injecting them brings `DOMException` too.

use super::super::{Ast, toplevel_binds};
use super::event_src::{EVENT_SRC, NO_SIGNAL_CHECK};

pub(super) const EVENT: &str = "Event";
pub(super) const TARGET: &str = "EventTarget";

/// Run only for a program that spells one of the names (the entry scan
/// of `injected_globals`); answers whether the classes were injected.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) -> bool {
    let free = free_reads(ast);
    let read = |name: &str| {
        super::reads_through_global_object(ast, name) || free.iter().any(|n| n == name)
    };
    if !read(EVENT) && !read(TARGET) {
        return false;
    }
    let event = Binding::of(ast, EVENT, "__Event");
    let target = Binding::of(ast, TARGET, "__EventTarget");
    let mut src = (EVENT_SRC.replace("$SIGNAL_CHECK", NO_SIGNAL_CHECK))
        .replace("$SIGNAL_FOLLOW", "")
        .replace("$E", event.class)
        .replace("$T", target.class);
    for b in [&event, &target] {
        if !b.own {
            src = super::with_global_property(ast, &src, b.class);
        }
    }
    super::parse_in_front(ast, &src, "Event");
    true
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
        let done = inject(&mut ast);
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
    fn a_declaration_of_one_name_hides_the_injected_class() {
        let src = "class Event { x = 1; }\nconsole.log(new Event().x, new EventTarget());\n";
        let (done, ast) = injected(src);
        assert!(done);
        assert!(toplevel_binds(&ast, "__Event") && toplevel_binds(&ast, "EventTarget"));
    }
}
