//! The string-keyed own properties of a built-in constructor or
//! namespace object, for a compiler that answers
//! `Map.hasOwnProperty("groupBy")` without running the program.
//!
//! The runtime enumerates the same set from four parts — the
//! `prototype` entry, the rows of [`NS_STATIC_TABLE`] under the
//! object's name, the data constants, and Symbol's well-known
//! names — plus the `length` and `name` every function carries.
//! The statics are read off the table itself here; the three
//! small lists below are pinned to the runtime's by its tests.
//!
//! An answer holds for a program that has not written to or
//! deleted from the object.

use crate::ns_static::{NS_STATIC_UNKNOWN, ns_static_id};

/// §21.1.2 — the Number constructor's value properties.
pub const NUMBER_DATA_CONSTANTS: [&str; 8] = [
    "EPSILON",
    "MAX_SAFE_INTEGER",
    "MAX_VALUE",
    "MIN_SAFE_INTEGER",
    "MIN_VALUE",
    "NaN",
    "NEGATIVE_INFINITY",
    "POSITIVE_INFINITY",
];

/// §21.3.1 — the Math object's value properties.
pub const MATH_DATA_CONSTANTS: [&str; 8] = [
    "E", "LN10", "LN2", "LOG10E", "LOG2E", "PI", "SQRT1_2", "SQRT2",
];

/// §20.4.2 — the Symbol constructor's well-known symbols, by
/// property name.
pub const WELL_KNOWN_SYMBOL_NAMES: [&str; 15] = [
    "asyncDispose",
    "asyncIterator",
    "dispose",
    "hasInstance",
    "isConcatSpreadable",
    "iterator",
    "match",
    "matchAll",
    "replace",
    "search",
    "species",
    "split",
    "toPrimitive",
    "toStringTag",
    "unscopables",
];

/// The namespace objects: ordinary objects, with none of a
/// function's `prototype` / `length` / `name`.
const NAMESPACE_OBJECTS: [&str; 4] = ["Math", "JSON", "Reflect", "console"];

/// Whether `name` is a string-keyed own property of the built-in
/// constructor or namespace object `ns`.
pub fn builtin_own_key(ns: &str, name: &str) -> bool {
    if ns_static_id(ns, name) != NS_STATIC_UNKNOWN {
        return true;
    }
    if NAMESPACE_OBJECTS.contains(&ns) {
        return ns == "Math" && MATH_DATA_CONSTANTS.contains(&name);
    }
    matches!(name, "prototype" | "length" | "name")
        || (ns == "Number" && NUMBER_DATA_CONSTANTS.contains(&name))
        || (ns == "Symbol" && WELL_KNOWN_SYMBOL_NAMES.contains(&name))
}
