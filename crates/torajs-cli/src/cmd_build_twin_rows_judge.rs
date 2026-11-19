//! The escape half of the class-method row judgment
//! ([`crate::cmd_build_twin_rows`]): the struct types the reached
//! bodies let escape, the rows an escaping type may view, and the
//! program facts that keep every row.

use std::collections::HashMap;
use torajs_core::ast::PropKey;
use torajs_core::ssa::{ClassLayoutMeta, Function, InstKind, Module, Type};

/// Calls after which some prototype may be reachable without any
/// instance escaping in a way the walk follows: the class registry's
/// readers, class evaluation units, the global object and eval, and
/// the roads the drop proofs also treat as unseen (Reflect, Proxy, an
/// arguments object, `with`, a script, a constructor as a value).
const KEEP_ALL_PREFIXES: [&str; 20] = [
    "__torajs_anyv_class_get",
    "__torajs_anyv_proto_get",
    "__torajs_obj_proto_borrowed",
    "__torajs_class_source_for_cell",
    "__torajs_class_kind_derived",
    "__torajs_class_default_proto",
    "__torajs_class_unit",
    "__torajs_unit_",
    "__torajs_globalthis_object",
    "__torajs_global_eval",
    "__torajs_reflect_",
    "__torajs_anyv_reflect_",
    "__torajs_ns_object_reflect",
    "__torajs_proxy",
    "__torajs_arguments",
    "__torajs_body_arguments",
    "__torajs_with_",
    "__torajs_script_",
    "__torajs_builtin_ctor_value",
    "__torajs_anyv_construct",
];

/// The subclass prototype link: a user class hierarchy.
const HIERARCHY: &str = "__torajs_proto_link_fresh";

/// The runtime kernels an instance may be handed to without leaving
/// the typed lanes: refcount and release traffic (the cycle
/// collector's candidate buffer, directly or through the bag-carrying
/// instance's slow path, the weak registry's death notice and
/// the expando bag's release free cells, never hand one out), the
/// null check.
fn keeps_instance(name: &str) -> bool {
    matches!(
        name,
        "__torajs_rc_inc"
            | "__torajs_rc_dec"
            | "__torajs_obj_drop_sized"
            | "__torajs_drop_release"
            | "__torajs_cycle_buffer"
            | "__torajs_obj_buffer_slow"
            | "__torajs_weakref_target_dying"
            | "__torajs_obj_props_drop_slow"
            | "__torajs_heap_nullish_check"
    )
}

/// The struct types the scanned bodies let escape, each with the
/// first reason found.
pub(crate) struct Judgment<'m> {
    module: &'m Module,
    escaped: HashMap<u32, String>,
}

impl<'m> Judgment<'m> {
    pub(crate) fn new(module: &'m Module) -> Self {
        Judgment {
            module,
            escaped: HashMap::new(),
        }
    }

    pub(crate) fn scan(&mut self, funcs: impl Iterator<Item = &'m Function>) {
        let module = self.module;
        let escaped = crate::cmd_build_value_escape::escapes(
            module,
            funcs,
            |t| match t {
                Type::Obj(s) | Type::Inline(s) => Some(s.0),
                _ => None,
            },
            // a class's release fn (`__drop_<C>`), by id: a user fn may
            // spell the same name
            |fid, name| module.class_drop_fns.contains(&fid) || keeps_instance(name),
        );
        for (s, why) in escaped {
            self.escaped.entry(s).or_insert(why);
        }
    }

    /// Per row: whether it has methods and an escaping struct type may
    /// view one of its instances.
    pub(crate) fn viewed_rows(&self) -> Vec<bool> {
        let module = self.module;
        (module.class_layouts.iter())
            .map(|cl| {
                !cl.methods.is_empty()
                    && self.escaped.keys().any(|&s| {
                        (module.struct_layouts.get(s as usize))
                            .is_none_or(|fields| may_view(fields, cl))
                    })
            })
            .collect()
    }

    /// `kept`, unless it keeps every row with methods or a program fact
    /// over `funcs` (the scanned bodies) keeps them all.
    pub(crate) fn finish(
        &self,
        kept: Vec<bool>,
        funcs: impl Iterator<Item = &'m Function>,
    ) -> Vec<bool> {
        let module = self.module;
        let n = module.class_layouts.len();
        let diag = std::env::var_os("TORAJS_TWIN_ROWS_DIAG").is_some();
        if diag {
            for (s, why) in &self.escaped {
                eprintln!("[twin-rows] sid {s} escapes: {why}");
            }
        }
        let dropped = module.class_layouts.iter().zip(&kept);
        if !dropped
            .into_iter()
            .any(|(cl, k)| !cl.methods.is_empty() && !k)
        {
            return vec![true; n];
        }
        let why = match program_facts(module, funcs) {
            (Some(road), _) => Some(road),
            (None, true) if !self.escaped.is_empty() => {
                Some("a class hierarchy with an escaping instance")
            }
            _ if !torajs_unit_build::class_cells::class_cells_stay_private(module) => {
                Some("a class cell leaves its prologue")
            }
            _ => None,
        };
        if let Some(why) = why {
            if diag {
                eprintln!("[twin-rows] keep all: {why}");
            }
            return vec![true; n];
        }
        kept
    }
}

/// (the first call taking a road to a prototype, a user class
/// hierarchy) over `funcs`. Each callee is classified once, on its
/// first call.
fn program_facts<'m>(
    module: &'m Module,
    funcs: impl Iterator<Item = &'m Function>,
) -> (Option<&'m str>, bool) {
    // 0 unseen, 1 neither, 2 a road, 3 the hierarchy link
    let mut kind = vec![0u8; module.funcs.len()];
    let mut hierarchy = false;
    for i in funcs.flat_map(|f| &f.blocks).flat_map(|b| &b.insts) {
        let InstKind::Call(fid, _) = &i.kind else {
            continue;
        };
        let name = module.funcs[fid.0 as usize].name.as_str();
        let k = &mut kind[fid.0 as usize];
        if *k == 0 {
            *k = if KEEP_ALL_PREFIXES.iter().any(|p| name.starts_with(p)) {
                2
            } else if name == HIERARCHY {
                3
            } else {
                1
            };
        }
        match *k {
            2 => return (Some(name), hierarchy),
            3 => hierarchy = true,
            _ => {}
        }
    }
    (None, hierarchy)
}

/// Whether a value of a struct type with `fields` may be an instance
/// of the class `cl`: its fields are a prefix of the class's, in
/// offset order. A row without field metadata answers yes (it is kept
/// from the start).
fn may_view(fields: &[(PropKey, Type)], cl: &ClassLayoutMeta) -> bool {
    if cl.field_metadata.is_empty() {
        return true;
    }
    let mut own: Vec<_> = cl.field_metadata.iter().collect();
    own.sort_by_key(|fm| fm.offset);
    fields.len() <= own.len()
        && fields
            .iter()
            .zip(&own)
            .all(|((name, _), fm)| fm.name == *name)
}
