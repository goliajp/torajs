//! Pass 0 `declare_intrinsic` group: the String kernels that search
//! with a position argument (the `fromIndex` / `position` /
//! `endPosition` overloads of `indexOf`, `lastIndexOf`, `startsWith`,
//! `endsWith`, `includes`), and the `_v` twins of every String kernel
//! that takes a string argument.
//!
//! A twin reads each string operand by its header flags, so a substring
//! view (`Type::Substr`: `s[i]`, `s.charAt(i)`, a split part, a view's
//! `slice`) is read in place; the plain kernels read the owned-Str
//! layout only. The compiler picks a twin when an operand is statically
//! `Substr` ([`super`]), so owned-Str calls
//! never pay the flag test, and a program without such a call never
//! links one. The twins are declared only for a program that calls one
//! of these methods by name ([`is_twin_method`]), the only calls that
//! reach [`super::twin`].
//! The search twins exist only in their `_from` shape: the 1-arg
//! spellings pass the position the spec defaults to.

use crate::ssa::{Module, Type};
use crate::ssa_lower::declare_intrinsic;

/// Whether `name` is one of the method names whose lowering asks for a
/// `_v` twin (`search` routes through `indexOf`). Asked of every member
/// name of every program, so one length-keyed match, not a list walk.
pub(crate) fn is_twin_method(name: &str) -> bool {
    matches!(
        name,
        "indexOf"
            | "lastIndexOf"
            | "includes"
            | "startsWith"
            | "endsWith"
            | "search"
            | "replace"
            | "replaceAll"
            | "padStart"
            | "padEnd"
            | "split"
    )
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct StrArgIds {
    pub index_of_from: crate::ssa::Kernel,
    pub last_index_of_from: crate::ssa::Kernel,
    pub starts_with_from: crate::ssa::Kernel,
    pub ends_with_from: crate::ssa::Kernel,
    pub includes_from: crate::ssa::Kernel,
    /// `None` when the program names no method [`is_twin_method`] takes
    pub twins: Option<TwinIds>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TwinIds {
    pub index_of_from_v: crate::ssa::Kernel,
    pub last_index_of_from_v: crate::ssa::Kernel,
    pub includes_from_v: crate::ssa::Kernel,
    pub starts_with_from_v: crate::ssa::Kernel,
    pub ends_with_from_v: crate::ssa::Kernel,
    pub replace_v: crate::ssa::Kernel,
    pub replace_all_v: crate::ssa::Kernel,
    pub replace_fn_v: crate::ssa::Kernel,
    pub replace_all_fn_v: crate::ssa::Kernel,
    pub pad_start_v: crate::ssa::Kernel,
    pub pad_end_v: crate::ssa::Kernel,
    pub split_v: crate::ssa::Kernel,
    pub split_count_v: crate::ssa::Kernel,
    pub replace_any_repl_v: crate::ssa::Kernel,
}

macro_rules! decl {
    ($module:ident, $fn_table:ident, $name:literal, [$($param:ident),*], $ret:ident) => {
        declare_intrinsic($module, $fn_table, $name, &[$(Type::$param),*], Type::$ret)
    };
}

pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) -> StrArgIds {
    let (m, t) = (module, fn_table);
    StrArgIds {
        index_of_from: decl!(m, t, "__torajs_str_index_of_from", [Ptr, Ptr, I64], I64),
        last_index_of_from: decl!(
            m,
            t,
            "__torajs_str_last_index_of_from",
            [Ptr, Ptr, I64],
            I64
        ),
        starts_with_from: decl!(m, t, "__torajs_str_starts_with_from", [Ptr, Ptr, I64], Bool),
        ends_with_from: decl!(m, t, "__torajs_str_ends_with_from", [Ptr, Ptr, I64], Bool),
        includes_from: decl!(m, t, "__torajs_str_includes_from", [Ptr, Ptr, I64], Bool),
        twins: None,
    }
}

pub(crate) fn declare_twins(module: &mut Module, fn_table: &mut crate::ssa::FnTable) -> TwinIds {
    let (m, t) = (module, fn_table);
    TwinIds {
        index_of_from_v: decl!(m, t, "__torajs_str_index_of_from_v", [Ptr, Ptr, I64], I64),
        last_index_of_from_v: decl!(
            m,
            t,
            "__torajs_str_last_index_of_from_v",
            [Ptr, Ptr, I64],
            I64
        ),
        includes_from_v: decl!(m, t, "__torajs_str_includes_from_v", [Ptr, Ptr, I64], Bool),
        starts_with_from_v: decl!(
            m,
            t,
            "__torajs_str_starts_with_from_v",
            [Ptr, Ptr, I64],
            Bool
        ),
        ends_with_from_v: decl!(m, t, "__torajs_str_ends_with_from_v", [Ptr, Ptr, I64], Bool),
        replace_v: decl!(m, t, "__torajs_str_replace_v", [Str, Str, Str], Str),
        replace_all_v: decl!(m, t, "__torajs_str_replace_all_v", [Str, Str, Str], Str),
        replace_fn_v: decl!(m, t, "__torajs_str_replace_fn_v", [Str, Str, Ptr], Str),
        replace_all_fn_v: decl!(m, t, "__torajs_str_replace_all_fn_v", [Str, Str, Ptr], Str),
        pad_start_v: decl!(m, t, "__torajs_str_pad_start_v", [Str, I64, Str], Str),
        pad_end_v: decl!(m, t, "__torajs_str_pad_end_v", [Str, I64, Str], Str),
        split_v: decl!(m, t, "__torajs_str_split_v", [Str, Str], Ptr),
        split_count_v: decl!(m, t, "__torajs_str_split_count_v", [Str, Str], I64),
        replace_any_repl_v: decl!(
            m,
            t,
            "__torajs_str_replace_any_repl_v",
            [Str, Str, Any, I64],
            Str
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // the String.prototype methods of ECMA-262 §22.1.3 and Annex B.2.2
    const METHODS: &str = "anchor at big blink bold charAt charCodeAt codePointAt concat \
        endsWith fixed fontcolor fontsize includes indexOf isWellFormed italics lastIndexOf link \
        localeCompare match matchAll normalize padEnd padStart repeat replace replaceAll search \
        slice small split startsWith strike sub substr substring sup toLocaleLowerCase \
        toLocaleUpperCase toLowerCase toString toUpperCase toWellFormed trim trimEnd trimLeft \
        trimRight trimStart valueOf";

    /// The method a twin's symbol serves: `__torajs_str_replace_all_fn_v`
    /// is `replaceAll`'s.
    fn method_of(symbol: &str) -> String {
        let mut stem = symbol
            .strip_prefix("__torajs_str_")
            .and_then(|s| s.strip_suffix("_v"))
            .expect("a twin is spelled __torajs_str_<kernel>_v");
        for shape in ["_from", "_fn", "_count", "_any_repl"] {
            stem = stem.strip_suffix(shape).unwrap_or(stem);
        }
        let mut words = stem.split('_');
        let mut name = words.next().unwrap_or_default().to_string();
        for w in words {
            let mut cs = w.chars();
            name.extend(cs.next().map(|c| c.to_ascii_uppercase()));
            name.push_str(cs.as_str());
        }
        name
    }

    /// `is_twin_method` decides which programs declare the twins that
    /// `super::twin` hands out: a twin's method missing from it panics the
    /// compiler at `view_twins`, and a method in it with no twin declares
    /// the fourteen functions for nothing.
    #[test]
    fn twin_methods_are_the_methods_the_twins_serve() {
        let mut module = Module::default();
        let mut fn_table = crate::ssa::FnTable::default();
        let ids = declare_twins(&mut module, &mut fn_table);
        let twins = [
            ids.index_of_from_v,
            ids.last_index_of_from_v,
            ids.includes_from_v,
            ids.starts_with_from_v,
            ids.ends_with_from_v,
            ids.replace_v,
            ids.replace_all_v,
            ids.replace_fn_v,
            ids.replace_all_fn_v,
            ids.pad_start_v,
            ids.pad_end_v,
            ids.split_v,
            ids.split_count_v,
            ids.replace_any_repl_v,
        ];
        assert_eq!(fn_table.iter().count(), twins.len());
        for id in twins {
            assert!(fn_table.iter().any(|(_, v)| *v == id));
        }
        let served: Vec<String> = fn_table.keys().map(method_of).collect();
        for m in &served {
            // a twin whose method is_twin_method refuses
            assert!(is_twin_method(m), "{m}");
        }
        for m in METHODS.split_whitespace() {
            // `search` lowers through indexOf
            let has_twin = served.iter().any(|s| s == m) || m == "search";
            assert_eq!(is_twin_method(m), has_twin, "{m}");
        }
    }
}
