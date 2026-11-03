//! Member-name ids of the property reads and writes through an `any`
//! receiver, beside the method ids of the parent.

/// RegExp property-read ids (Any-method-call RFC 20260704 C4-3c-2)
/// — `r.source` / `r.lastIndex` / flag booleans through an `any`
/// receiver. ssa-lower interns the member NAME into one of these at
/// the read site; `__torajs_any_regexp_prop` switches on the id
/// (same append-only ABI contract as the method ids above).
pub const ANY_RPROP_SOURCE: i64 = 0;
pub const ANY_RPROP_FLAGS: i64 = 1;
pub const ANY_RPROP_LAST_INDEX: i64 = 2;
pub const ANY_RPROP_GLOBAL: i64 = 3;
pub const ANY_RPROP_IGNORE_CASE: i64 = 4;
pub const ANY_RPROP_MULTILINE: i64 = 5;
pub const ANY_RPROP_DOT_ALL: i64 = 6;
pub const ANY_RPROP_UNICODE: i64 = 7;
pub const ANY_RPROP_STICKY: i64 = 8;

/// Write-site member-name hint for `__torajs_any_member_set` —
/// `arr.length = n` through an `any` receiver must NOT become an
/// expando shadow (reads answer the real length field), so the
/// lowering interns `length` into this id and the runtime rejects
/// the Arr arm loudly (truncation semantics are a recorded
/// follow-up). Same append-only ABI contract as the ids above.
pub const ANY_WPROP_ARR_LENGTH: i64 = 100;

/// Write-site hint: the checker admitted the value into the field of
/// the receiver's class type, and the receiver may be an instance of
/// another class laying the field out elsewhere, whose own slot for
/// the name then takes a heap value (cell kind and class the checker
/// vouched for) instead of the declared-field shadow its typed readers
/// never look at. It stands in for the name's own hint: every hint
/// comparison keeps a key-name fallback.
pub const ANY_WPROP_SLOT_ADMITTED: i64 = 1 << 32;

/// Compile-time member-name → RegExp-prop id intern (`None` = not a
/// RegExp accessor name; the member fallback keeps its normal
/// route).
pub fn any_regexp_prop_id(name: &str) -> Option<i64> {
    match name {
        "source" => Some(ANY_RPROP_SOURCE),
        "flags" => Some(ANY_RPROP_FLAGS),
        "lastIndex" => Some(ANY_RPROP_LAST_INDEX),
        "global" => Some(ANY_RPROP_GLOBAL),
        "ignoreCase" => Some(ANY_RPROP_IGNORE_CASE),
        "multiline" => Some(ANY_RPROP_MULTILINE),
        "dotAll" => Some(ANY_RPROP_DOT_ALL),
        "unicode" => Some(ANY_RPROP_UNICODE),
        "sticky" => Some(ANY_RPROP_STICKY),
        _ => None,
    }
}
