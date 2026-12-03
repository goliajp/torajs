//! The marker spellings `__name(...)` the parser writes for shapes that
//! have no flat type-name form.

use crate::ast::scoped_type_decls::type_query::TYPE_QUERY;

/// `__rest(inner)`: a rest parameter's slot in a function type.
pub(crate) fn rest(inner: &str) -> String {
    format!("__rest({inner})")
}

/// The inner text of `__rest(inner)`; no trimming.
pub(crate) fn rest_inner(a: &str) -> Option<&str> {
    a.strip_prefix("__rest(")?.strip_suffix(')')
}

/// Does `a` open with the rest slot marker `__rest(`? A nullish
/// wrapper is not looked through.
pub(crate) fn is_rest(a: &str) -> bool {
    a.starts_with("__rest(")
}

/// `__folded(inner)`: a callback return the spec converts to `inner`
/// rather than requires.
pub(crate) fn folded(inner: &str) -> String {
    format!("__folded({inner})")
}

/// The inner text of `__folded(inner)`; no trimming.
pub(crate) fn folded_inner(a: &str) -> Option<&str> {
    a.strip_prefix("__folded(")?.strip_suffix(')')
}

/// `__inlobj(f|g)`: an object type literal, its members already
/// spelled `name:type`.
pub(crate) fn inlobj(fields: &[String]) -> String {
    format!("__inlobj({})", fields.join("|"))
}

/// Does `a` open with the object type literal marker `__inlobj(`? A
/// nullish wrapper is not looked through.
pub(crate) fn is_inlobj(a: &str) -> bool {
    a.starts_with("__inlobj(")
}

/// Is `a` exactly the memberless object type literal `__inlobj()`?
pub(crate) fn is_empty_inlobj(a: &str) -> bool {
    a == "__inlobj()"
}

/// The member text of `__inlobj(f|g)`, still joined by `|`; no
/// trimming.
#[inline(always)]
pub(crate) fn inlobj_body(a: &str) -> Option<&str> {
    a.strip_prefix("__inlobj(")?.strip_suffix(')')
}

/// Does `a` open with the union marker `__union(`?
pub(crate) fn is_union(a: &str) -> bool {
    a.starts_with("__union(")
}

/// The member text of `__union(a|b)`, still joined by `|`; no trimming
/// and no bracket-depth check.
pub(crate) fn union_body(a: &str) -> Option<&str> {
    a.strip_prefix("__union(")?.strip_suffix(')')
}

/// `__dict(key|value)`: a dictionary type.
pub(crate) fn dict(key: &str, value: &str) -> String {
    format!("__dict({key}|{value})")
}

/// The `key|value` text of `__dict(key|value)`; no trimming.
pub(crate) fn dict_body(a: &str) -> Option<&str> {
    a.strip_prefix("__dict(")?.strip_suffix(')')
}

/// Does `a` open with the dictionary marker `__dict(`? A nullish
/// wrapper is not looked through.
pub(crate) fn is_dict(a: &str) -> bool {
    a.starts_with("__dict(")
}

/// `__typeof(path)`: a type query over the entity name `path`.
pub(crate) fn type_query(path: &str) -> String {
    format!("{TYPE_QUERY}{path})")
}

/// `__env(a|b)`: a lifted body's env parameter, listing the captured
/// names.
pub(crate) fn env(caps: &[String]) -> String {
    format!("__env({})", caps.join("|"))
}

/// The capture list of `__env(a|b)`, still joined by `|`; no trimming.
#[inline]
pub(crate) fn env_caps(a: &str) -> Option<&str> {
    a.strip_prefix("__env(")?.strip_suffix(')')
}

const NONNULL: &str = "__nonnull__";

/// The type a non-null assertion `e!` carries as its `as` target: not a
/// type, an instruction to drop `null | undefined` from the operand's.
pub(crate) fn nonnull() -> String {
    NONNULL.to_string()
}

pub(crate) fn is_nonnull(a: &str) -> bool {
    a == NONNULL
}

const ARGVPTR: &str = "__argvptr()";

/// The type of the hidden argv pointer parameter `arguments` lowers to.
pub(crate) fn argvptr() -> String {
    ARGVPTR.to_string()
}

#[inline]
pub(crate) fn is_argvptr(a: &str) -> bool {
    a == ARGVPTR
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_spell_their_payload() {
        assert_eq!(rest("number[]"), "__rest(number[])");
        let fields = ["x:number".to_string(), "y:string".to_string()];
        assert_eq!(inlobj(&fields), "__inlobj(x:number|y:string)");
        assert_eq!(inlobj(&[]), "__inlobj()");
        assert!(is_inlobj(&inlobj(&fields)));
        assert!(is_inlobj("__inlobj(x:number"));
        assert!(!is_inlobj(" __inlobj()"));
        assert!(!is_inlobj("__null(__inlobj())"));
        assert_eq!(inlobj_body(&inlobj(&fields)), Some("x:number|y:string"));
        assert_eq!(inlobj_body("__inlobj()"), Some(""));
        assert_eq!(inlobj_body("__inlobj(x:number"), None);
        assert_eq!(inlobj_body(" __inlobj()"), None);
        assert!(is_empty_inlobj(&inlobj(&[])));
        assert!(!is_empty_inlobj(&inlobj(&fields)));
        assert!(!is_empty_inlobj("__inlobj( )"));
        assert!(is_union("__union(number|string)"));
        assert!(!is_union(" __union(number)"));
        assert!(!is_union("number|string"));
        assert_eq!(dict("string", "number"), "__dict(string|number)");
        assert!(is_dict(&dict("string", "number")));
        assert!(is_dict("__dict(string|number"));
        assert!(!is_dict(" __dict(string|number)"));
        assert!(!is_dict("__null(__dict(string|number))"));
        assert!(!is_dict("__union(string|number)"));
        assert!(is_rest(&rest("number[]")));
        assert!(is_rest("__rest(T"));
        assert!(!is_rest(" __rest(T)"));
        assert!(!is_rest("__null(__rest(T))"));
        assert!(!is_rest("__fn(__rest(T))->(void)"));
        assert_eq!(type_query("a.b"), "__typeof(a.b)");
        assert_eq!(env(&[]), "__env()");
        let caps = ["a".to_string(), "__this".to_string()];
        assert_eq!(env(&caps), "__env(a|__this)");
    }

    #[test]
    fn inner_readers_take_the_spelling_as_is() {
        assert_eq!(rest_inner("__rest(number[])"), Some("number[]"));
        assert_eq!(rest_inner(&rest("T")), Some("T"));
        assert_eq!(rest_inner(" __rest(T)"), None);
        assert_eq!(rest_inner("__rest(T"), None);
        assert_eq!(folded("number"), "__folded(number)");
        assert_eq!(folded_inner("__folded(number)"), Some("number"));
        assert_eq!(folded_inner("__folded(a)|b)"), Some("a)|b"));
        assert_eq!(folded_inner("number"), None);
        assert_eq!(env_caps("__env(a|__this)"), Some("a|__this"));
        assert_eq!(env_caps("__env()"), Some(""));
        assert_eq!(env_caps(" __env()"), None);
        assert_eq!(env_caps("__env(a"), None);
        assert_eq!(union_body("__union(number|string)"), Some("number|string"));
        assert_eq!(union_body("__union(number|string"), None);
        assert_eq!(union_body(" __union(number)"), None);
        assert_eq!(union_body("__union(a)|b)"), Some("a)|b"));
        assert_eq!(dict_body(&dict("string", "number")), Some("string|number"));
        assert_eq!(dict_body("__dict(string|number"), None);
        assert_eq!(dict_body(" __dict(string|number)"), None);
        assert_eq!(dict_body("__dict(a)|b)"), Some("a)|b"));
    }

    #[test]
    fn nonnull_round_trips_exactly() {
        assert!(is_nonnull(&nonnull()));
        assert!(!is_nonnull(" __nonnull__"));
        assert!(!is_nonnull("__nonnull__ "));
        assert!(!is_nonnull("any"));
    }

    #[test]
    fn argvptr_spells_the_marker() {
        assert_eq!(argvptr(), "__argvptr()");
        assert!(is_argvptr(&argvptr()));
        assert!(!is_argvptr("__argvptr"));
    }
}
