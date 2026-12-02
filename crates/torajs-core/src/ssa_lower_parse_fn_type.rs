//! Function-type annotation decoder, shared by the bare `__fn(P)->(R)`
//! spelling and its closure-repr twins (`__cls(`, `__mth(`, a rest-tail
//! `__fn(`), plus the one rewrite that turns a bare function type into
//! the closure cell a storing slot holds.
//!
//! The encoding is the one `parser::parse_type_ann` produces, decoded
//! the same depth-aware way as `check.rs::resolve_type_ann` so SSA and
//! check agree on the signature structure.

use crate::ast::type_ann::marker;
use crate::ast::{GenericStructDecls, PropKey};
use std::collections::HashMap;

use crate::ssa::Type;
use crate::ssa_lower::intern_fn_sig;
use crate::ssa_lower_parse_type::parse_type;

/// A slot that stores a function value holds the refcounted closure
/// cell, never a bare code address: a `Type::FnSig` becomes the
/// `Type::Closure` of the same signature, anything else passes through.
pub(crate) fn closure_repr(ty: Type) -> Type {
    match ty {
        Type::FnSig(sig) => Type::Closure(sig),
        t => t,
    }
}

/// Decode a function type into `Type::Closure(id)` (`closure`) or
/// `Type::FnSig(id)`. `rest` is the annotation past its opening
/// parenthesis; `s` is the whole annotation and only feeds panics.
///
/// A `__rest(E[])` segment gets no static param slot: the interned sig
/// is the fixed prefix, and calls through the slot dispatch via the
/// boxed dual entry (`closure_call_variadic`), which never reads the
/// static params. Only the closure repr meets one, since a rest-tail
/// `__fn(` decodes as a closure.
///
/// Each param and the return recurse through `parse_type`, threading
/// the parent walk's alias / arr-layout / fn-sig / generic-struct /
/// struct-layout / inst-memo state.
#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_fn_type(
    s: &str,
    rest: &str,
    closure: bool,
    aliases: &HashMap<String, Type>,
    arr_layouts: &mut crate::ssa::ArrLayouts,
    fn_sigs: &mut crate::ssa::FnSigs,
    generic_struct_decls: &GenericStructDecls,
    struct_layouts: &mut Vec<Vec<(PropKey, Type)>>,
    inst_memo: &mut crate::ssa_lower_parse_type::InstMemo,
) -> Type {
    let kind = if closure { "cls-type" } else { "fn-type" };
    let bytes = rest.as_bytes();
    let mut depth: i32 = 1;
    let mut close_idx = None;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    close_idx = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close_idx.unwrap_or_else(|| panic!("ssa-lower: malformed {kind} `{s}`"));
    let params_str = &rest[..close];
    let after = &rest[close + 1..];
    let ret_str = crate::ast::type_ann::fnsig::ret_of_tail(after)
        .unwrap_or_else(|| panic!("ssa-lower: malformed {kind} ret `{s}`"));

    // split params at depth-0 `|` on the checker's own splitter, so the
    // two sides of this encoding cannot disagree about what nests
    let mut params: Vec<Type> = Vec::new();
    for seg in crate::ast::type_ann::scan::split_top_pipe(params_str) {
        if !marker::is_rest(seg) {
            params.push(parse_type(
                Some(seg),
                aliases,
                arr_layouts,
                fn_sigs,
                generic_struct_decls,
                struct_layouts,
                inst_memo,
            ));
        }
    }
    let ret = parse_type(
        Some(ret_str),
        aliases,
        arr_layouts,
        fn_sigs,
        generic_struct_decls,
        struct_layouts,
        inst_memo,
    );
    let id = intern_fn_sig(fn_sigs, params, ret);
    if closure {
        Type::Closure(id)
    } else {
        Type::FnSig(id)
    }
}
