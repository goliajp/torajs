//! The questions the compiler asks of a global by name, each one flag
//! column of the table read for one row.

use torajs_target::Profile;

use super::{
    EVERY, Global, INJ, KNOWN, Kind, Layer, OBJ, OPEN, STAND, TABLE, TOF, TOM, Typeof, UNCAP, row,
};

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

/// Whether `name` is a global the compiler knows by name that an
/// ordinary binding can shadow: every row but the primitive values
/// (`undefined` / `NaN` / `Infinity`, which a few passes read as
/// literals), the global object itself, and the module names that are
/// no global binding at all (`fs`, `os`, a reserved spelling).
pub(crate) fn is_shadowable_global(name: &str) -> bool {
    row(name).is_some_and(|r| {
        r.name() == name
            && name != "globalThis"
            && !matches!(r.kind, Kind::Value(_))
            && r.asks & (KNOWN | UNCAP | INJ) != 0
    })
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

/// What `typeof` answers for the global object's property `name` as
/// the host puts it there: every injected constructor and function,
/// `fetch`, and the two injected namespace objects. `None` for a name
/// whose value is no fixed kind (an event handler property is null
/// until the program sets one) and for a name the table does not put
/// on the global object this way.
pub(crate) fn probe_typeof(name: &str) -> Option<&'static str> {
    match name {
        "onerror" | "onunhandledrejection" | "onrejectionhandled" => None,
        "crypto" | "navigator" => Some("object"),
        "fetch" => Some("function"),
        _ => row_with(name, INJ)
            .filter(|r| r.name() == name)
            .and_then(|r| match r.kind {
                Kind::Constructor | Kind::Function => Some("function"),
                Kind::Namespace | Kind::Value(_) => None,
            }),
    }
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
