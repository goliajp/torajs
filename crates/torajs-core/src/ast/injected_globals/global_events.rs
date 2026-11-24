//! The global object's event surface (WinterTC Minimum Common API §5.2
//! and §6): `reportError`, the `onerror` / `onunhandledrejection` /
//! `onrejectionhandled` handlers, and `addEventListener` /
//! `removeEventListener` / `dispatchEvent` on the global. §6 says the
//! global object should be an `EventTarget` that fires `error`,
//! `unhandledrejection` and `rejectionhandled` by HTML's "report an
//! exception" and rejection tracking; a runtime whose global object is
//! no `EventTarget` must leave the three handlers out. tr has no runtime
//! global object of that shape, so the three methods forward to one
//! hidden `EventTarget`, which is what an event's `target` reads.
//!
//! Each name is injected only for a program that reads it free (or as
//! `globalThis.<name>`); a program that declares one keeps its own and
//! the injection takes `__global_<name>`, still the global object's
//! property of the name unless a script's top-level `var` or function
//! declares it ([`super::script_owns_property`]). Every name comes when the
//! program uses the global object as a value, which may reach any of
//! them.
//!
//! - A handler is a listener added when the target is made, so it runs
//!   before every listener the program adds, whenever the program set
//!   it (HTML adds it when it first becomes non-null). It runs with an
//!   undefined `this`.
//! - `reportError(e)` fires a cancelable trusted `ErrorEvent`; when no
//!   one canceled it, the error goes to stderr as an uncaught throw's
//!   does and the run ends with 1, after the rest of the program ran.
//! - A rejection the exit sweep finds unhandled fires a cancelable
//!   `PromiseRejectionEvent`; a canceled one is not reported and does
//!   not make the exit code 1. A rejection is found unhandled only at
//!   exit, after which no handler can be attached, so `rejectionhandled`
//!   is never fired.

use super::super::{Ast, toplevel_binds};

pub(super) const REPORT: &str = "reportError";
pub(super) const ON_ERROR: &str = "onerror";
pub(super) const ON_REJECTION: &str = "onunhandledrejection";
pub(super) const ON_HANDLED: &str = "onrejectionhandled";
pub(super) const ADD: &str = "addEventListener";
pub(super) const REMOVE: &str = "removeEventListener";
pub(super) const DISPATCH: &str = "dispatchEvent";

/// Every name of the surface, in the order [`Wanted::names`] keeps.
pub(super) const NAMES: [&str; 7] = [
    REPORT,
    ON_ERROR,
    ON_REJECTION,
    ON_HANDLED,
    ADD,
    REMOVE,
    DISPATCH,
];

/// The names a program reads, each with the name it is declared as.
pub(super) struct Wanted {
    names: Vec<(&'static str, &'static str)>,
    /// Some name is reached through the global object as a value.
    global_value: bool,
    /// The names a script's top-level `var` or function declares, whose
    /// global property is the program's.
    script_owned: Vec<&'static str>,
}

impl Wanted {
    /// `None` when the program reads none of the names.
    pub(super) fn of(ast: &Ast, read: impl Fn(&str) -> bool) -> Option<Wanted> {
        let read: Vec<&str> = NAMES.into_iter().filter(|n| read(n)).collect();
        if read.is_empty() {
            return None;
        }
        let global_value = super::global_value_use(ast);
        let names: Vec<(&str, &str)> = (NAMES.into_iter())
            .filter(|n| global_value || read.contains(n))
            .map(|n| (n, declared_as(ast, n)))
            .collect();
        let script_owned = (names.iter())
            .filter(|(n, own)| n != own && super::script_owns_property(ast, n))
            .map(|(n, _)| *n)
            .collect();
        Some(Wanted {
            names,
            global_value,
            script_owned,
        })
    }

    fn has(&self, name: &str) -> bool {
        self.names.iter().any(|(n, _)| *n == name)
    }

    /// `reportError` fires an `ErrorEvent`.
    pub(super) fn error_event(&self) -> bool {
        self.has(REPORT)
    }

    /// An `unhandledrejection` listener can be added, so the exit sweep
    /// fires a `PromiseRejectionEvent`.
    pub(super) fn rejection_event(&self) -> bool {
        self.has(ON_REJECTION) || self.has(ADD)
    }

    /// The source, `$E` / `$T` left for the event classes, `err` the
    /// `ErrorEvent` class when the program has one, `rej` the
    /// `PromiseRejectionEvent` class when [`Self::rejection_event`].
    pub(super) fn source(&self, err: Option<&str>, rej: Option<&str>) -> String {
        let mut src = String::from(TARGET_SRC);
        let handlers = [
            (ON_ERROR, "error"),
            (ON_REJECTION, "unhandledrejection"),
            (ON_HANDLED, "rejectionhandled"),
        ];
        let mut any_handler = false;
        for (name, event) in handlers {
            if let Some(&(_, own)) = self.names.iter().find(|(n, _)| *n == name) {
                src.push_str(&handler_src(own, event, self.global_value));
                any_handler = true;
            }
        }
        if any_handler {
            let error_event = err.map_or(String::from("false"), |c| {
                format!("event instanceof {c} && event.type === \"error\"")
            });
            src.push_str(&HANDLE_SRC.replace("$IS_ERROR_EVENT", &error_event));
        }
        for &(name, own) in &self.names {
            let f = match name {
                REPORT => REPORT_SRC.replace("$ERR", err.expect("reportError brings ErrorEvent")),
                ADD => String::from(ADD_SRC),
                REMOVE => String::from(REMOVE_SRC),
                DISPATCH => String::from(DISPATCH_SRC),
                _ => continue,
            };
            src.push_str(&f.replace("$NAME", own));
            if self.global_value && !self.script_owned.contains(&name) {
                src.push_str(&format!("__torajs_global_fn_declare(\"{name}\", {own});\n"));
            }
        }
        if let Some(rej) = rej.filter(|_| self.rejection_event()) {
            src.push_str(&REJECTION_SRC.replace("$REJ", rej));
        }
        src
    }
}

/// The name `name` is declared as: its own unless the program declares it.
fn declared_as(ast: &Ast, name: &'static str) -> &'static str {
    if !toplevel_binds(ast, name) && !super::declares_class(ast, name) {
        return name;
    }
    match name {
        REPORT => "__global_reportError",
        ON_ERROR => "__global_onerror",
        ON_REJECTION => "__global_onunhandledrejection",
        ON_HANDLED => "__global_onrejectionhandled",
        ADD => "__global_addEventListener",
        REMOVE => "__global_removeEventListener",
        _ => "__global_dispatchEvent",
    }
}

const TARGET_SRC: &str = "const __global_target: $T = new $T();\n";

/// The handler `own` for `event`: a variable the program assigns, and
/// the listener that calls it. On the global object it is an accessor
/// over the variable.
fn handler_src(own: &str, event: &str, global_value: bool) -> String {
    let mut src = format!(
        "let {own}: any = null;\n\
         function __global_on_{event}(event: any): void {{\n  __global_handle({own}, event);\n}}\n\
         __global_target.addEventListener(\"{event}\", __global_on_{event});\n"
    );
    if global_value {
        src.push_str(&format!(
            "function __global_get_{event}(): any {{\n  return {own};\n}}\n\
             function __global_set_{event}(v: any): void {{\n  {own} = v;\n}}\n\
             Object.defineProperty(globalThis, \"on{event}\", {{ get: __global_get_{event}, set: __global_set_{event}, enumerable: true, configurable: true }});\n"
        ));
    }
    src
}

/// HTML §8.1.8.1 the event handler processing algorithm: `null` or a
/// primitive is no handler ([LegacyTreatNonObjectAsNull]); an
/// `OnErrorEventHandler` takes an error event's five fields and cancels
/// it by answering `true`, any other handler cancels by answering
/// `false`.
const HANDLE_SRC: &str = r#"function __global_handle(handler: any, event: any): void {
  if (handler === null || (typeof handler !== "object" && typeof handler !== "function")) {
    return;
  }
  if ($IS_ERROR_EVENT) {
    if (handler(event.message, event.filename, event.lineno, event.colno, event.error) === true) {
      event.preventDefault();
    }
  } else if (handler(event) === false) {
    event.preventDefault();
  }
}
"#;

/// HTML §8.1.4.6 report an exception: the message is
/// implementation-defined, and tr has no script location to give.
/// An error no one canceled is reported the way an uncaught throw is:
/// an Error by its name and message, a primitive by its string value,
/// any other object as `exception`.
const REPORT_SRC: &str = r#"function __global_error_text(e: any): string {
  if (e instanceof Error) {
    const m = String(e.message);
    return m === "" ? String(e.name) : String(e.name) + ": " + m;
  }
  if (e !== null && (typeof e === "object" || typeof e === "function")) {
    return "exception";
  }
  return String(e);
}
// set while the error event is being dispatched: an error reported
// meanwhile (a handler calling reportError) goes to the console as not
// canceled, without another event (the error reporting mode)
let __global_reporting: boolean = false;
function $NAME(e: any): void {
  const text = __global_error_text(e);
  if (!__global_reporting) {
    const event = new $ERR("error", { cancelable: true, message: "Uncaught " + text, error: e });
    event.isTrusted = true;
    __global_reporting = true;
    let reported: boolean = true;
    try {
      reported = __global_target.dispatchEvent(event);
    } finally {
      __global_reporting = false;
    }
    if (!reported) {
      return;
    }
  }
  console.error("error: uncaught " + text);
  __torajs_report_error_mark();
}
"#;

const ADD_SRC: &str = r#"function $NAME(type: string, callback: any, options?: any): void {
  __global_target.addEventListener(type, callback, options);
}
"#;

const REMOVE_SRC: &str = r#"function $NAME(type: string, callback: any, options?: any): void {
  __global_target.removeEventListener(type, callback, options);
}
"#;

const DISPATCH_SRC: &str = r#"function $NAME(event: $E): boolean {
  return __global_target.dispatchEvent(event);
}
"#;

/// HTML §8.1.4.7: the exit sweep calls the hook for a rejection still
/// unhandled; a canceled event tells the sweep not to report it.
const REJECTION_SRC: &str = r#"function __global_unhandled_rejection(reason: any, promise: any): void {
  const event = new $REJ("unhandledrejection", { cancelable: true, promise: promise, reason: reason });
  event.isTrusted = true;
  if (!__global_target.dispatchEvent(event)) {
    __torajs_unhandled_rejection_handled();
  }
}
__torajs_unhandled_rejection_hook(__global_unhandled_rejection);
"#;

#[cfg(test)]
mod tests {
    use crate::ast::{Ast, Expr, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        super::super::inject_web_globals(&mut ast, types);
        ast
    }

    fn calls(ast: &Ast, name: &str) -> bool {
        (ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == name))
    }

    #[test]
    fn report_error_brings_the_error_event_and_not_the_rejection_one() {
        let ast = injected("reportError(new Error(\"x\"));\n");
        for name in ["reportError", "ErrorEvent", "EventTarget", "Event"] {
            assert!(toplevel_binds(&ast, name), "{name}");
        }
        assert!(!toplevel_binds(&ast, "PromiseRejectionEvent"));
        assert!(!toplevel_binds(&ast, "onerror") && !toplevel_binds(&ast, "addEventListener"));
        assert!(calls(&ast, "__torajs_report_error_mark"));
        assert!(!calls(&ast, "__torajs_unhandled_rejection_hook"));
    }

    #[test]
    fn a_handler_assignment_is_a_read_of_the_name() {
        let ast = injected("onerror = (m: any) => true;\nconsole.log(1);\n");
        assert!(toplevel_binds(&ast, "onerror"));
        assert!(!toplevel_binds(&ast, "reportError"));
    }

    #[test]
    fn a_rejection_listener_installs_the_hook() {
        for src in [
            "onunhandledrejection = (e: any) => e.preventDefault();\n",
            "addEventListener(\"unhandledrejection\", (e: any) => {});\n",
        ] {
            let ast = injected(src);
            assert!(toplevel_binds(&ast, "PromiseRejectionEvent"), "{src}");
            assert!(calls(&ast, "__torajs_unhandled_rejection_hook"), "{src}");
        }
    }

    #[test]
    fn a_member_of_another_target_injects_nothing() {
        let src = "const o = { addEventListener(t: string) {} };\no.addEventListener(\"x\");\n";
        assert!(!toplevel_binds(&injected(src), "EventTarget"));
    }

    #[test]
    fn a_declared_name_keeps_the_programs_own() {
        let src =
            "function addEventListener(t: string) {}\naddEventListener(\"x\");\nreportError(1);\n";
        let ast = injected(src);
        assert!(toplevel_binds(&ast, "reportError"));
        assert!(!toplevel_binds(&ast, "__global_addEventListener"));
    }

    /// Some statement defines `name` on the global object as `class`.
    fn defines(ast: &Ast, name: &str, class: &str) -> bool {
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
    fn a_scripts_top_level_function_is_the_global_property() {
        let src = "function addEventListener() { return 7; }\nconsole.log((globalThis as any).addEventListener);\nreportError(1);\n";
        let own = "__global_addEventListener";
        assert!(defines(&injected(src), "addEventListener", own));
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        ast.sloppy_script_goal = true;
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        super::super::inject_web_globals(&mut ast, types);
        assert!(toplevel_binds(&ast, own));
        assert!(!defines(&ast, "addEventListener", own));
        assert!(defines(&ast, "reportError", "reportError"));
    }
}
