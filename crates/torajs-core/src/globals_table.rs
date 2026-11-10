//! Every global name the compiler knows by name, one row each, grouped
//! by layer: the ECMAScript built-ins (the same on every target), the
//! WinterTC common API names (`web-min`) and the host names (Node /
//! Bun). A web-min or host row lists the target profiles it exists on.
//!
//! Each question the compiler asks of a global by name is one flag
//! column, so a name's answers sit side by side in its row. The flags
//! record what each question answers today; where two of them look at
//! odds for one name, that is the current behavior, not a typo.
//!
//! A row holds no pointer: its name is a range of one string of every
//! name, and its profiles and `typeof` are small enums. The table then
//! needs no load-time fixup and sits with the code's read-only data.

use torajs_target::Profile;

/// A set of target profiles a row lists.
#[derive(Clone, Copy)]
pub(crate) enum Hosts {
    Every,
    Os,
}

impl Hosts {
    fn profiles(self) -> &'static [Profile] {
        match self {
            Hosts::Every => &[Profile::Native, Profile::Wasi, Profile::Freestanding],
            Hosts::Os => &[Profile::Native, Profile::Wasi],
        }
    }
}

/// Where a global comes from, and so which targets have it.
#[derive(Clone, Copy)]
pub(crate) enum Layer {
    /// ECMA-262: every target.
    Es,
    /// The WinterTC Minimum Common API: the listed profiles.
    WebMin(Hosts),
    /// Node / Bun host surface: the listed profiles.
    Host(Hosts),
}

/// The `typeof` of a primitive global.
#[derive(Clone, Copy)]
pub(crate) enum Typeof {
    Undefined,
    Number,
}

/// What the global's value is.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Constructor,
    /// A plain object holding statics (`Math`, `process`).
    Namespace,
    Function,
    /// A primitive value, with its `typeof`.
    Value(Typeof),
}

pub(crate) struct Global {
    /// The row's name: `ALL[start..start + len]`.
    start: u16,
    len: u8,
    layer: Layer,
    kind: Kind,
    asks: u8,
}

impl Global {
    pub(crate) fn name(&self) -> &'static str {
        let start = self.start as usize;
        &ALL[start..start + self.len as usize]
    }
}

const EVERY: Hosts = Hosts::Every;
const OS_HOSTS: Hosts = Hosts::Os;
const UNDEFINED: Typeof = Typeof::Undefined;
const NUMBER: Typeof = Typeof::Number;

/// The checker types a bare read as the namespace object
/// `Type::Object(name)`.
const OBJ: u8 = 1;
/// A known built-in global: a read that resolves nowhere is a compiler
/// bug rather than an undeclared name, and `globalThis.<name>` reads
/// it.
const KNOWN: u8 = 1 << 1;
/// An ordinary extensible object: a member tr does not model answers
/// `undefined` (and may be written) instead of failing the program.
const OPEN: u8 = 1 << 2;
/// A closure body reads it as the global, never as a capture.
const UNCAP: u8 = 1 << 3;
/// `typeof <name>.<member>` is classified by the member's shape.
const TOM: u8 = 1 << 4;
/// `typeof <name>` is answered at compile time, from [`Kind`].
const TOF: u8 = 1 << 5;
/// A §19.2 function property (or `fetch`) whose fold stands down when
/// the program writes that property of the global object: the call and
/// the value read both go through the global object. A write to any other known
/// global keeps the loud reject, since its bare read resolves through
/// lanes with no object-backed twin.
const STAND: u8 = 1 << 6;
/// A WinterTC name the program gets as injected TypeScript, only when
/// it reads the name: `globalThis.<name>` reads the bare name.
const INJ: u8 = 1 << 7;

const fn g(name: &'static str, layer: Layer, kind: Kind, asks: u8) -> Global {
    let i = index_of(name);
    let mut start = 0;
    let mut j = 0;
    while j < i {
        start += NAMES[j].len();
        j += 1;
    }
    Global {
        start: start as u16,
        len: name.len() as u8,
        layer,
        kind,
        asks,
    }
}

use Kind::{Constructor as Ctor, Function as Func, Namespace as Ns, Value};
use Layer::{Es, Host, WebMin};

/// Builds [`TABLE`] and [`row`] from one list of rows. `row` is a
/// `match` on the names, so a lookup compiles to the same string
/// dispatch a `matches!` over the names does, never a scan of the
/// table; each arm's index into the table is computed at compile
/// time. A name listed twice is an unreachable match arm.
macro_rules! globals {
    ($(g($name:literal, $layer:expr, $kind:expr, $asks:expr $(,)?),)*) => {
        const NAMES: &[&str] = &[$($name),*];

        /// Every name, back to back.
        const ALL: &str = concat!($($name),*);

        static TABLE: [Global; NAMES.len()] = [$(g($name, $layer, $kind, $asks)),*];

        fn row(name: &str) -> Option<&'static Global> {
            match name {
                $($name => Some(&TABLE[const { index_of($name) }]),)*
                _ => reserved_row(name),
            }
        }
    };
}

/// A runtime namespace's reserved spelling (`__torajs_process`, which a
/// built-in module's source reads) is the global of its program name:
/// every question asked of it answers as for that name.
fn reserved_row(name: &str) -> Option<&'static Global> {
    let program = crate::modules::load_builtin::namespace_spelling(name);
    if program == name { None } else { row(program) }
}

const fn index_of(name: &str) -> usize {
    let mut i = 0;
    while !str_eq(NAMES[i], name) {
        i += 1;
    }
    i
}

const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

globals! {
    // ECMA-262
    g("globalThis", Es, Ns, KNOWN | UNCAP | TOM | TOF),
    g("Math", Es, Ns, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("JSON", Es, Ns, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Reflect", Es, Ns, OBJ | OPEN | UNCAP | TOM | TOF),
    g("Object", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Function", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOF),
    g("Number", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("String", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Boolean", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Symbol", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("BigInt", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Array", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Date", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("RegExp", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Promise", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Map", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Set", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("Iterator", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOM | TOF),
    g("WeakMap", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOF),
    g("WeakSet", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOF),
    g("WeakRef", Es, Ctor, OBJ | KNOWN | OPEN | UNCAP | TOF),
    g("FinalizationRegistry", Es, Ctor, OBJ | KNOWN | UNCAP | TOF),
    g("Proxy", Es, Ctor, OBJ | UNCAP | TOF),
    g("ArrayBuffer", Es, Ctor, OBJ | UNCAP | TOF),
    g("DataView", Es, Ctor, OBJ | UNCAP | TOF),
    g("Int8Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("Uint8Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("Uint8ClampedArray", Es, Ctor, OBJ | UNCAP | TOF),
    g("Int16Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("Uint16Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("Int32Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("Uint32Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("Float16Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("Float32Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("Float64Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("BigInt64Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("BigUint64Array", Es, Ctor, OBJ | UNCAP | TOF),
    g("Error", Es, Ctor, KNOWN | UNCAP | TOM | TOF),
    g("TypeError", Es, Ctor, KNOWN | UNCAP | TOF),
    g("RangeError", Es, Ctor, KNOWN | UNCAP | TOF),
    g("ReferenceError", Es, Ctor, KNOWN | UNCAP | TOF),
    g("SyntaxError", Es, Ctor, KNOWN | UNCAP | TOF),
    g("EvalError", Es, Ctor, KNOWN | UNCAP | TOF),
    g("URIError", Es, Ctor, KNOWN | UNCAP | TOF),
    g("eval", Es, Func, KNOWN | UNCAP | TOF),
    g("parseInt", Es, Func, KNOWN | UNCAP | TOF | STAND),
    g("parseFloat", Es, Func, KNOWN | UNCAP | TOF | STAND),
    g("isNaN", Es, Func, KNOWN | UNCAP | TOF | STAND),
    g("isFinite", Es, Func, KNOWN | UNCAP | TOF | STAND),
    g("encodeURI", Es, Func, KNOWN | UNCAP | TOF | STAND),
    g("decodeURI", Es, Func, KNOWN | UNCAP | TOF | STAND),
    g("encodeURIComponent", Es, Func, KNOWN | UNCAP | TOF | STAND),
    g("decodeURIComponent", Es, Func, KNOWN | UNCAP | TOF | STAND),
    // §B.2.1
    g("escape", Es, Func, KNOWN | UNCAP | TOF),
    g("unescape", Es, Func, KNOWN | UNCAP | TOF),
    g("undefined", Es, Value(UNDEFINED), KNOWN | UNCAP | TOF),
    g("NaN", Es, Value(NUMBER), KNOWN | UNCAP),
    g("Infinity", Es, Value(NUMBER), KNOWN | UNCAP),
    // WinterTC Minimum Common API
    g(
        "console",
        WebMin(EVERY),
        Ns,
        OBJ | KNOWN | OPEN | UNCAP | TOM | TOF,
    ),
    g("performance", WebMin(EVERY), Ns, OBJ | UNCAP | TOF),
    g("queueMicrotask", WebMin(EVERY), Func, KNOWN | UNCAP),
    g("fetch", WebMin(OS_HOSTS), Func, KNOWN | STAND),
    g("crypto", WebMin(OS_HOSTS), Ns, INJ),
    g("DOMException", WebMin(EVERY), Ctor, INJ),
    g("URL", WebMin(EVERY), Ctor, INJ),
    g("TextEncoder", WebMin(EVERY), Ctor, INJ),
    g("TextDecoder", WebMin(EVERY), Ctor, INJ),
    g("atob", WebMin(EVERY), Func, INJ),
    g("btoa", WebMin(EVERY), Func, INJ),
    g("navigator", WebMin(EVERY), Ns, INJ),
    g("structuredClone", WebMin(EVERY), Func, INJ),
    g("Headers", WebMin(EVERY), Ctor, INJ),
    g("Event", WebMin(EVERY), Ctor, INJ),
    g("EventTarget", WebMin(EVERY), Ctor, INJ),
    g("AbortSignal", WebMin(EVERY), Ctor, INJ),
    g("AbortController", WebMin(EVERY), Ctor, INJ),
    // host
    g("process", Host(OS_HOSTS), Ns, OBJ | KNOWN | UNCAP | TOF),
    g("Bun", Host(OS_HOSTS), Ns, OBJ | KNOWN | UNCAP | TOF),
    // in a module these two are no global bindings: only the reserved
    // spellings a built-in module's source reads reach them
    g("fs", Host(OS_HOSTS), Ns, OBJ),
    g("fs_promises", Host(OS_HOSTS), Ns, OBJ),
    // the built-in `os` module, whose kernels read as this name
    g("os", Host(OS_HOSTS), Ns, 0),
    // the built-in `child_process` module, whose kernels read as this name
    g("child_process", Host(OS_HOSTS), Ns, 0),
    // the built-in `http` module, whose kernels read as this name
    g("http", Host(OS_HOSTS), Ns, 0),
}

fn row_with(name: &str, ask: u8) -> Option<&'static Global> {
    row(name).filter(|r| r.asks & ask != 0)
}

/// The table's own spelling of `name` when the checker types its bare
/// read as a namespace object.
pub(crate) fn ns_object(name: &str) -> Option<&'static str> {
    row_with(name, OBJ).map(|r| r.name())
}

pub(crate) fn is_known_builtin_global(name: &str) -> bool {
    row_with(name, KNOWN).is_some()
}

/// Whether the program gets `name` as injected TypeScript, only when
/// it reads the name.
pub(crate) fn is_injected_global(name: &str) -> bool {
    row_with(name, INJ).is_some()
}

/// The table's own spelling of `name` when it is a global object whose
/// unmodeled members answer `undefined`.
pub(crate) fn open_object(name: &str) -> Option<&'static str> {
    row_with(name, OPEN).map(|r| r.name())
}

/// Whether a closure body reads `name` as the global.
pub(crate) fn uncaptured(name: &str) -> bool {
    row_with(name, UNCAP).is_some()
}

/// Every name a closure body reads as the global.
pub(crate) fn uncaptured_names() -> impl Iterator<Item = &'static str> {
    (TABLE.iter())
        .filter(|r| r.asks & UNCAP != 0)
        .map(|r| r.name())
}

/// Whether `typeof <name>.<member>` is classified by the member's
/// shape.
pub(crate) fn typeof_member_ns(name: &str) -> bool {
    row_with(name, TOM).is_some()
}

/// The static `typeof` of the global's bare name; `None` when it is
/// not decided at compile time.
pub(crate) fn builtin_global_typeof(name: &str) -> Option<&'static str> {
    row_with(name, TOF).map(|r| match r.kind {
        Kind::Namespace => "object",
        Kind::Constructor | Kind::Function => "function",
        Kind::Value(Typeof::Undefined) => "undefined",
        Kind::Value(Typeof::Number) => "number",
    })
}

/// A §19.2 function property whose bare read stands down when the
/// program writes that property of the global object.
pub(crate) fn is_standdown_global_fn(name: &str) -> bool {
    row_with(name, STAND).is_some()
}

/// The profiles `name` exists on, when that is not every profile.
pub(crate) fn host_profiles(name: &str) -> Option<&'static [Profile]> {
    let profiles = match row(name)?.layer {
        Layer::Es => EVERY.profiles(),
        Layer::WebMin(h) | Layer::Host(h) => h.profiles(),
    };
    (profiles.len() < EVERY.profiles().len()).then_some(profiles)
}

#[cfg(test)]
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    TABLE.iter().map(|r| r.name())
}

#[cfg(test)]
mod tests {
    use super::{NAMES, TABLE, row};

    #[test]
    fn every_row_is_found_under_its_own_name() {
        assert_eq!(NAMES.len(), 83);
        for (i, r) in TABLE.iter().enumerate() {
            assert_eq!(r.name(), NAMES[i]);
            assert!(std::ptr::eq(row(r.name()).unwrap(), r), "{}", r.name());
        }
    }

    #[test]
    fn a_reserved_namespace_spelling_answers_its_program_row() {
        for (reserved, program) in [
            ("__torajs_process", "process"),
            ("__torajs_fs", "fs"),
            ("__torajs_fs_promises", "fs_promises"),
        ] {
            assert!(std::ptr::eq(row(reserved).unwrap(), row(program).unwrap()));
        }
        assert!(row("__torajs_Math").is_none());
    }

    #[test]
    fn a_name_outside_the_table_has_no_row() {
        for name in ["", "math", "Maths", "fs_promise", "require"] {
            assert!(row(name).is_none(), "{name}");
        }
    }
}
