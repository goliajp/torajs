//! Names of the classes desugar passes declare. Each holds `%`, which
//! no identifier can (not even through a `\u` escape), so a program's
//! own class never shares one: `class __Gen_x` stays the program's,
//! with every reading an ordinary class gets. Every such name still
//! starts with `__`, as all compiler-made names do.

/// A generator's state-machine class: `__Gen%<generator>`.
pub(crate) const GEN_CLASS: &str = "__Gen%";
/// The class a class expression is declared as: `__ClassExpr%<id>`.
pub(crate) const CLASS_EXPR: &str = "__ClassExpr%";
/// An object literal's nominal class: `__ObjLit%<n>`.
pub(crate) const OBJLIT_CLASS: &str = "__ObjLit%";
/// An inline interface witness: `__InlIface%<n>`.
pub(crate) const INLINE_IFACE: &str = "__InlIface%";

/// The state-machine class of generator `generator`.
pub(crate) fn gen_class(generator: &str) -> String {
    format!("{GEN_CLASS}{generator}")
}

/// The class of the class expression minted as `id`.
pub(crate) fn class_expr(id: impl std::fmt::Display) -> String {
    format!("{CLASS_EXPR}{id}")
}

/// Whether `c` can sit in a name: an identifier's characters or the
/// `%` of a desugared class. Scanners that split an annotation into
/// the names it spells use it, so `__Gen%g` is one name, not two.
pub(crate) fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == '%'
}

/// The names a type spelling holds, non-ASCII letters included: the
/// runs of [`is_name_char`] and alphanumeric characters, so
/// `Box<__ObjLit%1>[]` holds `Box` and `__ObjLit%1`. May yield empty
/// strings between separators.
pub(crate) fn names_in(spelling: &str) -> impl Iterator<Item = &str> {
    spelling.split(|c: char| !(c.is_alphanumeric() || is_name_char(c)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(s: &str) -> Vec<&str> {
        names_in(s).filter(|w| !w.is_empty()).collect()
    }

    #[test]
    fn a_desugared_class_is_one_name() {
        assert_eq!(names("__ObjLit%1[]"), ["__ObjLit%1"]);
        assert_eq!(names("Box<__Gen%g> | T"), ["Box", "__Gen%g", "T"]);
        assert_eq!(names("Map<$k, café>"), ["Map", "$k", "café"]);
    }
}
