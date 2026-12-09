//! T-24 per-class vtable globals, split out of
//! `ssa_lower_module_metadata` (that file answers the class-layout
//! metadata; this one the dispatch tables). Slot order matches
//! `ast.method_index` (sorted-by-name); for each class C, slot i
//! resolves to `__cm_<X>__M[i]` where X is the deepest ancestor of C
//! (incl. itself) with an own impl. Classes that don't appear in any
//! chain method's MRO still get an empty vtable so the layout stays
//! uniform.

use crate::ast::vtable_slot::heritage::{self, MonoIndex};
use crate::ast::vtable_slot::instance::InstanceRoots;
use crate::ssa::{self, Module, VtableGlobal};

pub(crate) fn populate_vtables(
    ast: &crate::ast::Ast,
    fn_table: &crate::ssa::FnTable,
    module: &mut Module,
) {
    if ast.method_index.is_empty() && ast.iface_slots.is_empty() {
        return;
    }
    let n_methods = ast.method_index.len();
    // Reverse method_index → ordered method names by slot.
    let mut methods_by_slot: Vec<&str> = vec![""; n_methods];
    for (m_name, idx) in &ast.method_index {
        methods_by_slot[*idx as usize] = m_name.as_str();
    }
    let mut class_names: Vec<String> = ast.class_parents.keys().cloned().collect();
    // A GENERIC class's instances come from mono factories
    // (`__new_<Base>$$<suffix>`) and need a vtable row per specialization:
    // a generic method's bare `__cm_` name never enters fn_table, so the
    // bare row's slots all miss. Slot resolution walks the same ancestor
    // chain, trying `__cm_<X>__<M>$$<suffix>` first, then the bare name.
    let mut mono_rows: Vec<(String, String)> = fn_table
        .keys()
        .filter_map(|k| {
            let rest = k.strip_prefix("__new_")?;
            // an any twin and a param-widened clone (`__new_C$$anyw1s`) build
            // the class's own instances, which wear the class's row
            if crate::check_monomorph_any_widen::struct_escape::is_twin(rest)
                || crate::ssa_lower_object_lit::alloc::param_widen_original(rest).is_some()
            {
                return None;
            }
            let (base, _) = rest.split_once("$$")?;
            ast.class_parents
                .contains_key(base)
                .then(|| (rest.to_string(), rest[base.len()..].to_string()))
        })
        .collect();
    mono_rows.sort();
    class_names.sort();
    let rows: Vec<(String, String)> = class_names
        .into_iter()
        .map(|c| (c, String::new()))
        .chain(mono_rows)
        .collect();
    let row_ctx = RowCtx {
        ast,
        fn_table,
        roots: InstanceRoots::new(ast),
        minted: MonoIndex::new(ast),
    };
    for (cname, suffix) in rows {
        let mut fn_ids: Vec<Option<ssa::FuncId>> = Vec::with_capacity(n_methods);
        let row_anns = heritage::row_anns(ast, &cname);
        for &m_name in &methods_by_slot {
            let fid = row_ctx.resolve(&cname, &suffix, row_anns.as_deref(), m_name);
            if fid.is_none() && row_anns.is_some() {
                row_ctx.assert_no_lost_body(&cname, m_name);
            }
            fn_ids.push(fid);
        }
        // a class's witness rows are its own (the thunks are minted
        // per class, inheritance already resolved inside them)
        for (iface, face) in &ast.iface_slots.faces {
            let thunk = crate::iface_witness::class_thunk(&cname, iface, face);
            fn_ids.push(fn_table.get(&thunk).copied());
        }
        module.vtable_globals.push(VtableGlobal {
            kind: crate::ssa::TableKind::Dispatch,
            class_name: cname,
            fn_ids,
        });
    }
    push_lit_rows(ast, fn_table, module, n_methods);
}

/// The body the instances of the class row `row` (`A`, `Box$$_f64`)
/// run for method `m`: the one its vtable row holds in `m`'s slot,
/// whether or not `m` has a slot.
pub(crate) fn row_body(
    ast: &crate::ast::Ast,
    fn_table: &crate::ssa::FnTable,
    row: &str,
    m: &str,
) -> Option<ssa::FuncId> {
    row_bodies(ast, fn_table)(row, m)
}

/// [`row_body`] for many rows and methods, what the resolution reads
/// built once.
pub(crate) fn row_bodies<'a>(
    ast: &'a crate::ast::Ast,
    fn_table: &'a crate::ssa::FnTable,
) -> impl Fn(&str, &str) -> Option<ssa::FuncId> + 'a {
    let row_ctx = RowCtx {
        ast,
        fn_table,
        roots: InstanceRoots::new(ast),
        minted: MonoIndex::new(ast),
    };
    move |row, m| {
        let suffix = row.find("$$").map_or("", |i| &row[i..]);
        row_ctx.resolve(row, suffix, heritage::row_anns(ast, row).as_deref(), m)
    }
}

/// What one class row's slot resolution reads.
struct RowCtx<'a> {
    ast: &'a crate::ast::Ast,
    fn_table: &'a crate::ssa::FnTable,
    roots: InstanceRoots<'a>,
    minted: MonoIndex,
}

impl RowCtx<'_> {
    /// The body row `cname` (minted under `suffix` and the type
    /// arguments `own`) holds in method `m`'s slot: the deepest
    /// ancestor, itself included, with its own impl. At each level the
    /// instance the heritage names comes first — a non-generic
    /// `A extends Box<number>` row has no suffix of its own to carry
    /// up — then the row's own suffix, then the bare name (non-generic
    /// ancestors and overriders). The row's suffix names a level's
    /// instance only while the heritage passes the row's arguments
    /// through unchanged: under `W<U> extends Box<U[]>` the
    /// `W<number>` row's `$$_f64` would pick `Box<number>`'s body.
    fn resolve(
        &self,
        cname: &str,
        suffix: &str,
        own: Option<&[String]>,
        m: &str,
    ) -> Option<ssa::FuncId> {
        let base = cname.split_once("$$").map_or(cname, |(b, _)| b);
        let mut cur = Some(base.to_string());
        let mut anns: Option<Vec<String>> = own.map(<[String]>::to_vec);
        let mut depth = 0u32;
        while let Some(name) = cur {
            if depth > 64 {
                break;
            }
            let bare = format!("__cm_{name}__{m}");
            let inherited = anns
                .as_deref()
                .filter(|a| !a.is_empty())
                .and_then(|a| self.minted.get(&bare, a))
                .and_then(|mono| self.fn_table.get(mono));
            let suffixed = (anns.as_deref() == own).then(|| format!("{bare}{suffix}"));
            if let Some(fid) = inherited
                .or_else(|| suffixed.and_then(|s| self.fn_table.get(&s)))
                .or_else(|| self.fn_table.get(&bare))
            {
                return Some(*fid);
            }
            cur = self.ast.class_parents.get(&name).and_then(|p| p.clone());
            if let Some(p) = &cur {
                let canon = |a: &str| self.roots.canon(a);
                anns = anns.map(|a| heritage::parent_anns(self.ast, &canon, &name, p, &a));
            }
            depth += 1;
        }
        None
    }

    /// A minted row whose slot `m` stayed empty while the nearest
    /// declarer of `m` on its chain has a body: an instance wearing the
    /// row would jump through a null slot, so the program is refused
    /// here. An abstract declaration is no body; its class has no
    /// instances of its own.
    fn assert_no_lost_body(&self, cname: &str, m: &str) {
        let Some(owners) = self.ast.method_owners.get(m) else {
            return;
        };
        let mut cur = cname.split_once("$$").map_or(cname, |(b, _)| b).to_string();
        for _ in 0..=self.ast.class_parents.len() {
            let body = format!("__cm_{cur}__{m}");
            if owners.contains(&cur) {
                assert!(
                    self.ast.abstract_methods.contains(&body),
                    "ssa-lower: vtable row `{cname}` inherits `{body}` but no instance of it \
                     was minted for the row; its `{m}` slot would be empty"
                );
                return;
            }
            let Some(p) = self.ast.class_parents.get(&cur).and_then(|p| p.clone()) else {
                return;
            };
            cur = p;
        }
    }
}

/// One row per object-literal layout that can stand in for an
/// interface (`ssa_lower_iface::lit_row_ifaces` — the same test the
/// literal's allocation makes): its method slots stay empty, its
/// interface slots hold the literal thunks.
fn push_lit_rows(
    ast: &crate::ast::Ast,
    fn_table: &crate::ssa::FnTable,
    module: &mut Module,
    n_methods: usize,
) {
    if ast.iface_slots.is_empty() {
        return;
    }
    for sid in 0..module.struct_layouts.len() {
        let ifaces = crate::ssa_lower_iface::lit_row_ifaces(ast, &module.struct_layouts[sid]);
        if ifaces.is_empty() {
            continue;
        }
        let mut fn_ids: Vec<Option<ssa::FuncId>> = vec![None; n_methods];
        for (iface, face) in &ast.iface_slots.faces {
            let fid = ifaces
                .contains(iface)
                .then(|| fn_table.get(&crate::iface_witness::lit_thunk(iface, face)))
                .flatten()
                .copied();
            fn_ids.push(fid);
        }
        module.vtable_globals.push(VtableGlobal {
            kind: crate::ssa::TableKind::Dispatch,
            class_name: crate::ssa_lower_iface::lit_row_name(ssa::StructId(sid as u32)),
            fn_ids,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Box<T>` declaring `get`, `Loud<T> extends Box<T>` overriding
    /// it, `A extends Box<number>`; `Box<number>` minted at two widths
    /// and `fn_table` holding `bodies`. `reshaped` adds
    /// `W<U> extends Box<U[]>` minted for `number`.
    fn rows(bodies: &[&str], abstract_get: bool, reshaped: bool) -> Module {
        let mut ast = crate::ast::Ast::default();
        for (c, p) in [("Box", None), ("Loud", Some("Box")), ("A", Some("Box"))] {
            ast.class_parents
                .insert(c.to_string(), p.map(str::to_string));
        }
        for c in ["Box", "Loud"] {
            ast.class_type_params
                .insert(c.to_string(), vec!["T".to_string()]);
        }
        for (c, a) in [("Loud", "T"), ("A", "number")] {
            ast.class_parent_type_args
                .insert(c.to_string(), vec![a.to_string()]);
        }
        ast.method_index.insert("get".to_string(), 0);
        let owners = vec!["Box".to_string(), "Loud".to_string()];
        ast.method_owners.insert("get".to_string(), owners);
        for (m, a) in [
            ("__new_Box$$_f64", "f64"),
            ("__cm_Box__get$$_f64", "f64"),
            ("__cm_Box__get$$_number", "number"),
        ] {
            ast.mono_type_args
                .insert(m.to_string(), vec![a.to_string()]);
        }
        if reshaped {
            ast.class_parents.insert("W".into(), Some("Box".into()));
            ast.class_type_params.insert("W".into(), vec!["U".into()]);
            ast.class_parent_type_args
                .insert("W".into(), vec!["U[]".into()]);
            ast.mono_type_args
                .insert("__new_W$$_f64".into(), vec!["f64".into()]);
        }
        if abstract_get {
            ast.abstract_methods.insert("__cm_Box__get".to_string());
        }
        let fn_table: crate::ssa::FnTable = (bodies.iter().enumerate())
            .map(|(i, b)| (b.to_string(), ssa::FuncId(i as u32)))
            .collect();
        let mut module = Module::default();
        populate_vtables(&ast, &fn_table, &mut module);
        module
    }

    fn slot_of(m: &Module, row: &str) -> Option<ssa::FuncId> {
        let r = m.vtable_globals.iter().find(|r| r.class_name == row);
        r.expect("every class has a row").fn_ids[0]
    }

    #[test]
    fn a_row_reads_the_instance_its_heritage_names() {
        let bodies = [
            "__cm_Box__get$$_f64",
            "__cm_Box__get$$_number",
            "__new_Box$$_f64",
        ];
        let m = rows(&bodies, false, false);
        // `A` has no suffix of its own: only the heritage names `number`
        assert_eq!(slot_of(&m, "A"), Some(ssa::FuncId(1)));
        assert_eq!(slot_of(&m, "Box$$_f64"), Some(ssa::FuncId(0)));
    }

    #[test]
    #[should_panic(expected = "no instance of it")]
    fn a_row_whose_inherited_instance_has_no_body_is_refused() {
        rows(&["__cm_Box__get$$_f64"], false, false);
    }

    #[test]
    #[should_panic(expected = "vtable row `W$$_f64` inherits `__cm_Box__get`")]
    fn a_reshaping_heritage_never_borrows_the_rows_own_suffix() {
        // `W<number>` inherits `Box<number[]>`'s `get`, never minted
        // here; `$$_f64` names `Box<number>`'s
        let bodies = [
            "__cm_Box__get$$_f64",
            "__cm_Box__get$$_number",
            "__new_W$$_f64",
        ];
        rows(&bodies, false, true);
    }

    #[test]
    fn an_abstract_declaration_leaves_its_slot_empty() {
        let m = rows(&["__cm_Box__get$$_f64"], true, false);
        assert_eq!(slot_of(&m, "A"), None);
    }
}
