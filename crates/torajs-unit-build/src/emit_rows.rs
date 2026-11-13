//! The rows of a unit's export data that come from its class layouts
//! and its exports, and the type spellings they name.

use std::collections::{HashMap, HashSet};

use torajs_core::ast::{PropKey, Stmt};
use torajs_core::ssa::{
    ClassLayoutMeta, MethodMetaSpec, Module, ShapeTables, StructId, shape_text,
};
use torajs_unit as fmt;

use crate::emit::Ids;
use crate::surface::{Exported, Surface};

/// The rows being filled, and the type spellings they name so far.
pub(crate) struct Rows<'a> {
    at: &'a Ids<'a>,
    module: &'a Module,
    surface: &'a Surface,
    pub(crate) types: Vec<String>,
    type_index: HashMap<String, u32>,
}

impl<'a> Rows<'a> {
    pub(crate) fn new(at: &'a Ids<'a>, module: &'a Module, surface: &'a Surface) -> Self {
        Rows {
            at,
            module,
            surface,
            types: Vec::new(),
            type_index: HashMap::new(),
        }
    }

    /// The index of the type spelled `text`.
    pub(crate) fn ty(&mut self, text: &str) -> u32 {
        if let Some(&i) = self.type_index.get(text) {
            return i;
        }
        let i = self.types.len() as u32;
        self.types.push(text.to_string());
        self.type_index.insert(text.to_string(), i);
        i
    }

    /// The class rows of the layouts the unit owns, tags from
    /// `base + 1`, and their method rows.
    pub(crate) fn classes(
        &mut self,
        owned: &[ClassLayoutMeta],
        base: u32,
    ) -> Result<(Vec<fmt::Class>, Vec<fmt::Method>), String> {
        let named: HashMap<&str, u32> = (owned.iter().enumerate())
            .filter(|(_, c)| c.is_named)
            .map(|(i, c)| (c.class_name.as_str(), i as u32))
            .collect();
        let mut classes = Vec::with_capacity(owned.len());
        let mut methods = Vec::new();
        for (i, c) in owned.iter().enumerate() {
            let name = c.class_name.as_str();
            let fields = (c.field_metadata.iter())
                .map(|f| fmt::Field {
                    name: f.name.lossy().into_owned(),
                    offset: f.offset,
                    ty: self.field_ann(name, &f.name).map(|t| self.ty(&t)),
                    type_tag: f.type_tag,
                })
                .collect();
            let parent = self
                .surface
                .parent(name)
                .and_then(|p| named.get(p).copied());
            classes.push(fmt::Class {
                name: name.to_string(),
                parent: parent.filter(|_| c.is_named),
                tag: base + 1 + i as u32,
                ctor: (c.is_named)
                    .then(|| self.at.lookup(&format!("__new_{name}")))
                    .flatten(),
                drop: self.drop_fn(name)?,
                fields,
                is_named: c.is_named,
                is_generic: c.is_generic,
                shown: c.shown,
            });
            for mm in &c.methods {
                methods.push(self.method(i as u32, mm)?);
            }
        }
        Ok((classes, methods))
    }

    /// The release function lowering made for the class `name`.
    fn drop_fn(&self, name: &str) -> Result<Option<u32>, String> {
        let want = format!("__drop_{name}");
        let m = self.module;
        (m.class_drop_fns.iter())
            .find(|f| m.func_name(**f) == want)
            .map(|f| self.at.func(*f))
            .transpose()
    }

    fn method(&self, class: u32, mm: &MethodMetaSpec) -> Result<fmt::Method, String> {
        let key = mm.name.lossy();
        let (kind, name) = match (key.strip_prefix("__getter_"), key.strip_prefix("__setter_")) {
            (Some(p), _) => (fmt::MethodKind::Getter, p),
            (_, Some(p)) => (fmt::MethodKind::Setter, p),
            _ => (fmt::MethodKind::Method, &*key),
        };
        let adapter = self.module.func_name(mm.adapter_fid);
        let body = adapter.strip_prefix("__boxed_").unwrap_or(adapter);
        Ok(fmt::Method {
            class,
            name: name.to_string(),
            func: self.at.by_name(body)?,
            kind,
            is_static: false,
            adapter: self.at.func(mm.adapter_fid)?,
            twin: mm.twin_adapter_fid.map(|f| self.at.func(f)).transpose()?,
            flags: fmt::MethodFlags {
                this_free: mm.this_free,
                twin_primary: mm.twin_primary,
                declared_here: mm.declared_here,
                touches_private: mm.touches_private,
            },
        })
    }

    /// The type the source writes for `field` of `class` or of the
    /// nearest ancestor declaring it; `None` when none writes one.
    fn field_ann(&self, class: &str, field: &PropKey) -> Option<String> {
        let unannotated = &self.surface.ast.field_modifiers.unannotated;
        let mut cur = Some(class);
        while let Some(c) = cur {
            let decl = self.surface.classes().find_map(|s| match s {
                Stmt::ClassDecl { name, fields, .. } if name == c => Some(fields),
                _ => None,
            });
            if let Some((_, ann)) = decl.and_then(|fs| fs.iter().find(|(f, _)| f == field)) {
                let bare = unannotated.contains(&(c.to_string(), field.clone()));
                return (!bare).then(|| ann.clone());
            }
            cur = self.surface.parent(c);
        }
        None
    }

    /// The export rows: each name the module exports a function, class
    /// or data global under.
    pub(crate) fn exports(&self, classes: &[fmt::Class]) -> Result<Vec<fmt::Export>, String> {
        let m = self.module;
        let mut out = Vec::new();
        for (name, local) in &self.surface.names {
            let decl = (self.surface.exports.iter()).find(|e| e.name() == local.as_str());
            let target = match decl {
                Some(Exported::Function(_)) => fmt::ExportTarget::Function(self.at.by_name(local)?),
                Some(Exported::Class(_)) => {
                    let i = (classes.iter()).position(|c| c.is_named && c.name == *local);
                    let i =
                        i.ok_or_else(|| format!("class `{local}` has no layout in the unit"))?;
                    fmt::ExportTarget::Class(i as u32)
                }
                // an exported const with no data global is the lint's to report
                Some(Exported::Const(_)) => {
                    match m.data_globals.iter().position(|g| g.name == *local) {
                        Some(i) => fmt::ExportTarget::Data(i as u32),
                        None => continue,
                    }
                }
                None => continue,
            };
            out.push(fmt::Export {
                name: name.clone(),
                target,
            });
        }
        Ok(out)
    }
}

/// The anonymous layouts among `owned`, tags from `base + 1`, each by
/// the text a program compiled against the unit spells the same layout
/// with (`ssa::shape_text`). A row whose cells list the layout's
/// fields in another creation order adds that order (`@1,0`); a
/// generic class's factory row is named by the class (`<G>a,b`). A
/// shape seen twice keeps its first tag.
pub(crate) fn anon(m: &Module, owned: &[ClassLayoutMeta], base: u32) -> Vec<fmt::AnonLayout> {
    let t = ShapeTables {
        structs: &m.struct_layouts,
        arrs: &m.arr_layouts,
        sigs: &m.signatures,
    };
    let mut seen = HashSet::new();
    (owned.iter().enumerate())
        .filter(|(_, c)| !c.is_named)
        .map(|(i, c)| fmt::AnonLayout {
            shape: shape(t, c),
            tag: base + 1 + i as u32,
        })
        .filter(|a| seen.insert(a.shape.clone()))
        .collect()
}

fn shape(t: ShapeTables<'_>, c: &ClassLayoutMeta) -> String {
    let sid = (c.class_name.strip_prefix("__anon_struct_")).and_then(|n| n.parse::<u32>().ok());
    let (Some(sid), false) = (sid, c.is_generic) else {
        let names: Vec<_> = (c.field_metadata.iter()).map(|f| f.name.lossy()).collect();
        return format!("<{}>{}", c.class_name, names.join(","));
    };
    let mut text = shape_text(t, StructId(sid));
    let layout = &t.structs[sid as usize];
    let slots: Vec<usize> = (c.field_metadata.iter())
        .map(|f| {
            layout
                .iter()
                .position(|(n, _)| *n == f.name)
                .unwrap_or(usize::MAX)
        })
        .collect();
    if slots.iter().enumerate().any(|(i, &s)| i != s) {
        let order: Vec<String> = slots.iter().map(usize::to_string).collect();
        text.push('@');
        text.push_str(&order.join(","));
    }
    text
}
