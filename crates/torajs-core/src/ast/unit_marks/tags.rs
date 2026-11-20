//! The class tags a precompiled unit fixed (`TORAJS_UNIT_TAGS=<unit
//! file>`). Code compiled into the unit stamps and tests those tags, so
//! a program compiled against it gives each class the unit names the
//! unit's tag, and each object layout the unit lists by shape the
//! unit's tag for that shape; its own classes and layouts take tags
//! after the unit's range. A tag of the range no layout of the program
//! takes keeps an empty row.

use std::collections::HashMap;
use std::rc::Rc;

use torajs_unit::{AnonLayoutRow, ClassRow, UnitView};

#[derive(PartialEq, Debug, Default, Clone)]
pub struct UnitTags {
    /// The built-in module the unit was compiled from (`events`).
    pub module: String,
    /// The highest tag the unit's range holds; the program's own tags
    /// start after it.
    pub last: u32,
    /// Each class the unit declares → its tag.
    pub named: HashMap<String, u32>,
    /// Each anonymous layout's shape text (`ssa::shape_text`) → its tag.
    pub anon: HashMap<String, u32>,
}

impl UnitTags {
    /// The tags of the unit `bytes` hold; `Err` when they do not read
    /// as a unit.
    pub fn of(bytes: &[u8]) -> Result<UnitTags, String> {
        let view = UnitView::parse(bytes).map_err(|e| e.to_string())?;
        UnitTags::read(&view)
    }

    /// [`UnitTags::of`] for bytes that read as a unit before
    /// ([`UnitView::accepted`]).
    pub fn accepted(bytes: &[u8]) -> Result<UnitTags, String> {
        let view = UnitView::accepted(bytes).map_err(|e| e.to_string())?;
        UnitTags::read(&view)
    }

    fn read(view: &UnitView) -> Result<UnitTags, String> {
        let name = view.name();
        let module = crate::modules::symbol::builtin_name(name)
            .ok_or_else(|| format!("unit name {name} is not a builtin: identity"))?;
        let named = (view.rows::<ClassRow>())
            .filter(|c| c.is_named)
            .map(|c| (c.name.to_string(), c.tag))
            .collect();
        let anon = (view.rows::<AnonLayoutRow>())
            .map(|a| (a.shape.to_string(), a.tag))
            .collect();
        Ok(UnitTags {
            module: module.to_string(),
            last: view.tags().end.saturating_sub(1),
            named,
            anon,
        })
    }
}

/// The tags `TORAJS_UNIT_TAGS` names, read once: `None` when it is
/// unset or empty. It needs the conservative mode and the `__vd_`
/// calls (`on`, `vd`), the two halves of a program that links a unit;
/// asked for without them, or naming a file that does not read as a
/// unit, the build stops.
pub(crate) fn from_env(on: bool, vd: bool) -> Result<Option<Rc<UnitTags>>, String> {
    let path = match std::env::var("TORAJS_UNIT_TAGS") {
        Ok(p) if !p.is_empty() => p,
        _ => return Ok(None),
    };
    if !(on && vd) {
        return Err(
            "TORAJS_UNIT_TAGS needs TORAJS_UNIT_CONSERVATIVE=1 and TORAJS_VD_ALIAS=1".to_string(),
        );
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("TORAJS_UNIT_TAGS `{path}`: {e}"))?;
    let tags = UnitTags::of(&bytes).map_err(|e| format!("TORAJS_UNIT_TAGS `{path}`: {e}"))?;
    Ok(Some(Rc::new(tags)))
}

/// Give each class the unit's module landed under its deconflicted
/// spelling (`__m<k>_<name>`, a declaration its importer does not see)
/// the tag the unit fixed for `<name>`: compiled on its own, the unit
/// spells it plainly. `landed` maps each built-in declaration to its
/// module.
pub(crate) fn name_hidden(tags: &mut Option<Rc<UnitTags>>, landed: &super::BuiltinDecls) {
    let Some(tags) = tags else {
        return;
    };
    let hidden: Vec<(String, u32)> = (landed.iter())
        .filter(|(_, m)| **m == tags.module)
        .filter_map(|(n, _)| {
            let plain = crate::ssa_lower_inner::body_passes_fn_name::strip_module_mangle(n);
            let tag = *tags.named.get(plain).filter(|_| plain != n)?;
            Some((n.clone(), tag))
        })
        .collect();
    if !hidden.is_empty() {
        Rc::make_mut(tags).named.extend(hidden);
    }
}

#[cfg(test)]
mod tests {
    use super::{UnitTags, name_hidden};
    use std::rc::Rc;

    #[test]
    fn a_hidden_class_of_the_units_module_takes_its_plain_names_tag() {
        let unit = UnitTags {
            module: "events".into(),
            named: [("__CodedError".to_string(), 8)].into(),
            ..UnitTags::default()
        };
        let mut tags = Some(Rc::new(unit));
        let landed = [
            ("__m3___CodedError", "events"),
            ("__m4___CodedError", "assert"),
            ("__m5_Other", "events"),
            ("EventEmitter", "events"),
        ];
        let landed = landed.map(|(n, m)| (n.to_string(), m.to_string())).into();
        name_hidden(&mut tags, &landed);
        let named = &tags.unwrap().named;
        assert_eq!(named.get("__m3___CodedError"), Some(&8));
        assert_eq!(named.len(), 2);
    }

    fn unit_named(name: &str) -> Vec<u8> {
        use torajs_unit as fmt;
        let frame = fmt::Frame {
            alloca_bytes: 0,
            callee_saved_gpr_mask: 0,
            callee_saved_fpr_mask: 0,
            fpr_save_bytes: 0,
            uses_calls: false,
            zeroed: None,
            in_slots: 0,
            pops: 0,
        };
        let init = fmt::Function {
            symbol: "init".into(),
            code: vec![0; 4],
            frame,
            loops: Vec::new(),
            relocs: Vec::new(),
        };
        let unit = fmt::Unit {
            name: name.into(),
            isa: fmt::Isa::Aarch64,
            format: fmt::Format::MachO,
            target_facts: Vec::new(),
            source_hash: [0; 32],
            tags: 1..1,
            deps: Vec::new(),
            init: 0,
            exports: Vec::new(),
            types: Vec::new(),
            signatures: Vec::new(),
            classes: Vec::new(),
            methods: Vec::new(),
            anon_layouts: Vec::new(),
            data: Vec::new(),
            data_relocs: Vec::new(),
            strings: Vec::new(),
            fn_names: Vec::new(),
            functions: vec![init],
            scan_facts: Vec::new(),
        };
        unit.write()
    }

    #[test]
    fn a_unit_is_named_by_its_builtin_identity() {
        let tags = UnitTags::of(&unit_named("builtin:error")).unwrap();
        assert_eq!(tags.module, "error");
        let err = UnitTags::of(&unit_named("error")).unwrap_err();
        assert!(err.contains("not a builtin: identity"), "{err}");
    }
}
