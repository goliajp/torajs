//! The v6 unit format records symbol spellings. Keep its lookup order
//! even when two typed sources have the same spelling.

use std::borrow::Cow;

use torajs_core::ssa::{Module, THEN_TWINS_TABLE};

use super::{Names, RefClass, SYNTHESIZED};

pub(super) fn target_name(module: &Module, name: Cow<'_, str>) -> String {
    let indexed = |p: &str| name.strip_prefix(p).and_then(|n| n.parse::<usize>().ok());
    match indexed("__torajs_fn_").or_else(|| indexed("__torajs_boxed_")) {
        Some(index) => module.funcs[index].name.as_str().to_string(),
        None => name.into_owned(),
    }
}

impl Names<'_> {
    pub(super) fn v6_declared(&self, name: &str) -> Result<RefClass, String> {
        if name.starts_with("__vd_") {
            return Ok(RefClass::VdDecl);
        }
        if SYNTHESIZED.contains(&name) {
            return Ok(RefClass::Synthesized);
        }
        if self.in_runtime(name) {
            return Ok(RefClass::RuntimeCall);
        }
        if self.in_overlay(name) {
            return Ok(RefClass::Overlay);
        }
        let m = self.module;
        if (m.unit_code.iter()).any(|f| m.funcs[f.0 as usize].name.as_str() == name) {
            return Ok(RefClass::LinkedUnit);
        }
        Err(name.to_string())
    }

    pub(super) fn v6_address(&self, sym: &str) -> Result<RefClass, String> {
        let indexed =
            |prefix: &str| (sym.strip_prefix(prefix)).and_then(|n| n.parse::<usize>().ok());
        let m = self.module;
        let fn_index = indexed("__torajs_fn_").or_else(|| indexed("__torajs_boxed_"));
        let class = if let Some(n) = fn_index {
            // the code generator spells a declaration's address by its
            // index too; tr build renames it to the declared name
            let f = &m.funcs[n];
            if f.is_declaration() {
                return self.v6_declared(f.name.as_str());
            }
            RefClass::FnAddr
        } else if indexed("__torajs_str_lit_").is_some() || indexed("__torajs_str_dyn_").is_some() {
            RefClass::Str
        } else if indexed("__torajs_baked_regex_").is_some() {
            RefClass::BakedRegex
        } else if m.data_globals.iter().any(|g| g.name == sym) {
            RefClass::DataGlobal
        } else if sym.starts_with("__fncell_") {
            RefClass::FnCell
        } else if sym == THEN_TWINS_TABLE {
            RefClass::ThenTwins
        } else if sym.starts_with("__vtable_") {
            RefClass::Vtable
        } else if sym.starts_with("__vd_") {
            RefClass::VdDecl
        } else if indexed("__frame_desc_").is_some_and(|index| {
            index < m.suspend_fns.len() && sym == format!("__frame_desc_{index}")
        }) {
            RefClass::FrameDesc
        } else if m
            .funcs
            .iter()
            .any(|f| !f.is_declaration() && f.name.as_str() == sym)
        {
            RefClass::FnAddr
        } else if self.in_runtime(sym) {
            RefClass::RuntimeStatic
        } else if self.in_overlay(sym) {
            RefClass::Overlay
        } else {
            return Err(sym.to_string());
        };
        Ok(class)
    }
}
