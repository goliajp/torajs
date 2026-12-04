//! Pass 0 `declare_intrinsic` group: Annex B B.2.2 String.prototype
//! HTML methods (`torajs-str/html.rs` kernels).
//!
//! Two shapes only: the four attributed forms (anchor / fontcolor /
//! fontsize / link) take `(Str, Str) -> Str`; the nine plain wraps
//! (big / blink / bold / fixed / italics / small / strike / sub /
//! sup) take `(Str) -> Str`.

use crate::ssa::Kernel;
use crate::ssa::{Module, Type};
use crate::ssa_lower::declare_intrinsic;

pub(crate) struct StrHtmlIds {
    pub str_anchor: Kernel,
    pub str_fontcolor: Kernel,
    pub str_fontsize: Kernel,
    pub str_link: Kernel,
    pub str_big: Kernel,
    pub str_blink: Kernel,
    pub str_bold: Kernel,
    pub str_fixed: Kernel,
    pub str_italics: Kernel,
    pub str_small: Kernel,
    pub str_strike: Kernel,
    pub str_sub: Kernel,
    pub str_sup: Kernel,
}

pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) -> StrHtmlIds {
    let mut attr = |name: &'static str| {
        declare_intrinsic(module, fn_table, name, &[Type::Str, Type::Str], Type::Str)
    };
    let str_anchor = attr("__torajs_str_anchor");
    let str_fontcolor = attr("__torajs_str_fontcolor");
    let str_fontsize = attr("__torajs_str_fontsize");
    let str_link = attr("__torajs_str_link");
    let mut plain =
        |name: &'static str| declare_intrinsic(module, fn_table, name, &[Type::Str], Type::Str);
    StrHtmlIds {
        str_anchor,
        str_fontcolor,
        str_fontsize,
        str_link,
        str_big: plain("__torajs_str_big"),
        str_blink: plain("__torajs_str_blink"),
        str_bold: plain("__torajs_str_bold"),
        str_fixed: plain("__torajs_str_fixed"),
        str_italics: plain("__torajs_str_italics"),
        str_small: plain("__torajs_str_small"),
        str_strike: plain("__torajs_str_strike"),
        str_sub: plain("__torajs_str_sub"),
        str_sup: plain("__torajs_str_sup"),
    }
}
