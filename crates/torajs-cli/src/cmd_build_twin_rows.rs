//! Which class-method rows keep their adapter and `__cmany_` twin
//! columns.
//!
//! A row's columns are read only by runtime entries that take a
//! receiver from the any world: the any-receiver method call and the
//! accessor faces find the adapter, and the reified method faces of a
//! class's prototype route a re-bound foreign receiver to the twin
//! (`__torajs_struct_method_twin_at`). A receiver of the any world is
//! an instance that left the typed lanes, or one reached through a
//! prototype, which is reachable only from a value of the any world
//! (an instance of the class, or of a class whose prototype chain runs
//! through it, through `Object.getPrototypeOf` / `constructor` / an
//! inherited member read) or the class or prototype cell itself. So a
//! class none of whose instances can leave the typed lanes
//! ([`crate::cmd_build_value_escape`]), in a program whose class cells
//! stay inside their prologue and whose code takes none of the other
//! roads to a prototype ([`KEEP_ALL_PREFIXES`]), never has a column
//! read: its rows point at a loud-reject stub instead
//! ([`row_replacements`]), and the adapter and twin bodies nothing
//! else calls are neither compiled nor linked. Their any-lane member
//! reads would otherwise keep the whole dispatch world alive.
//!
//! An instance of class `C` may sit in a value of any struct type
//! whose fields are a prefix of `C`'s — the only views of `C`'s
//! layout that read `C`'s fields at their own offsets — so an escaping
//! value of such a type keeps `C`'s rows. A program with a user class
//! hierarchy (`__torajs_proto_link_fresh` links a subclass prototype
//! to its parent's) keeps every row as soon as any instance escapes.

use std::collections::HashMap;
use torajs_codegen::CompiledFunction;
use torajs_codegen::frame::FrameLayout;
use torajs_core::ast::PropKey;

use torajs_core::ssa::{ClassLayoutMeta, Function, InstKind, Module, Type, reach};
use torajs_link::format::ObjectFormat;

use crate::cmd_build_glue::Glue;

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

/// The reject pad's fam id for a dropped twin column: the TypeError
/// names a "class method twin".
const TWIN_REJECT_FAM: u32 = 59;

/// The stub a dropped twin column points at. The dot keeps it apart
/// from every user fn name, and it is not exported, so only
/// a row that points at it roots it for the link.
const TWIN_REJECT_SYM: &str = "__torajs.twin_stripped";

/// Per `module.class_layouts` row: `None` while its column stays, else
/// the fn index its slots bake instead, for the adapter column and
/// for the twin column. A wrong judgment then fails loud: a face
/// routing a receiver to a dropped column lands on a stub that throws
/// the named TypeError, where a 0 would run the mono body over the
/// foreign receiver's layout. The stub is appended to `funcs` once,
/// when some row needs it.
pub(crate) fn row_replacements<F: ObjectFormat, I: Glue>(
    module: &Module,
    funcs: &mut Vec<CompiledFunction>,
) -> (Vec<Option<u32>>, Vec<Option<u32>>) {
    let kept = twin_rows_kept(module);
    let twins_kept = if strip_all_forced() {
        vec![false; kept.len()]
    } else {
        kept.clone()
    };
    let adapters_kept: Vec<bool> = (module.class_layouts.iter().zip(&kept))
        .map(|(cl, k)| *k || !adapter_judged(cl))
        .collect();
    let both: Vec<bool> = (adapters_kept.iter().zip(&twins_kept))
        .map(|(a, t)| *a && *t)
        .collect();
    let stubs = replacements::<F, I>(&both, funcs);
    let adapter = (adapters_kept.iter().zip(&stubs))
        .map(|(k, s)| s.filter(|_| !k))
        .collect();
    (adapter, stubs)
}

/// Per row: the stub its dropped columns bake (`!kept[row]`), for a
/// decided `kept`.
pub(crate) fn replacements<F: ObjectFormat, I: Glue>(
    kept: &[bool],
    funcs: &mut Vec<CompiledFunction>,
) -> Vec<Option<u32>> {
    if kept.iter().all(|k| *k) {
        return vec![None; kept.len()];
    }
    let stub = funcs.len() as u32;
    let (bytes, relocs) =
        crate::cmd_build_dispatch_stubs::reject_stub_body::<F, I>(TWIN_REJECT_FAM);
    funcs.push(CompiledFunction {
        name: TWIN_REJECT_SYM.into(),
        bytes,
        relocs,
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    });
    kept.iter().map(|k| (!k).then_some(stub)).collect()
}

/// Diagnosis override — drops every twin column onto the reject stub,
/// to exercise it in a program whose faces do route to a twin.
fn strip_all_forced() -> bool {
    std::env::var_os("TORAJS_TWIN_ROWS_STRIP_ALL").is_some_and(|v| v != "0")
}

/// Per `module.class_layouts` row: whether its columns stay, judged by
/// [`rows_reached`] over `module` with the code generator's runtime
/// symbols as extra roots.
pub(crate) fn twin_rows_kept(module: &Module) -> Vec<bool> {
    rows_reached(module, &torajs_codegen::RUNTIME_SYMBOLS).0
}

/// Per `module.class_layouts` row, whether the any world may invoke
/// its methods (its adapter and twin columns stay), and per function,
/// whether the program reaches its body (`torajs_core::ssa::reach`).
///
/// A row's adapter and twin run only for a receiver of the any world:
/// an escaped instance the row's class may view, or one reached
/// through a prototype. So what those bodies do (they box their
/// receiver and their results: they work through the any lane) keeps
/// no row unless an escape elsewhere already keeps that row. The walk
/// starts with no row column rooted, scans the reached bodies for
/// escapes, roots the columns of the rows an escaping type may view,
/// and repeats until no further row is kept. A program fact that
/// keeps every row then roots every column. Judging a module already
/// pruned to these bodies answers the same rows.
pub(crate) fn rows_reached(module: &Module, extern_names: &[&str]) -> (Vec<bool>, Vec<bool>) {
    let n = module.class_layouts.len();
    if !module.class_layouts.iter().any(|cl| !cl.methods.is_empty()) {
        let all = reach::RowRoots::Adapters(&[]);
        return (
            vec![true; n],
            reach::Reach::new(module, all, extern_names).live(),
        );
    }
    let mut walk = reach::Reach::new(module, reach::RowRoots::Unjudged, extern_names);
    for (row, cl) in module.class_layouts.iter().enumerate() {
        if !adapter_judged(cl) {
            walk.keep_adapters(row);
        }
    }
    let mut scanned = vec![false; module.funcs.len()];
    let mut j = Judgment::new(module);
    let mut kept = vec![false; n];
    loop {
        let fresh: Vec<usize> = (0..scanned.len())
            .filter(|&i| !scanned[i] && walk.reaches(i))
            .collect();
        for &i in &fresh {
            scanned[i] = true;
        }
        j.scan(fresh.iter().map(|&i| &module.funcs[i]));
        let more: Vec<usize> = (j.viewed_rows().into_iter().enumerate())
            .filter(|&(row, v)| v && !kept[row])
            .map(|(row, _)| row)
            .collect();
        if more.is_empty() {
            break;
        }
        for row in more {
            kept[row] = true;
            walk.keep_row(row);
        }
    }
    let reached = (scanned.iter().zip(&module.funcs)).filter_map(|(s, f)| s.then_some(f));
    let kept = j.finish(kept, reached);
    if kept.iter().all(|k| *k) {
        for row in 0..n {
            walk.keep_row(row);
        }
    }
    (kept, walk.live())
}

/// Whether the escape walk can tell that no instance of the row's
/// class reaches the any world. A row without field metadata is a
/// class whose instances are not struct cells of its own layout (a
/// subclass of a built-in such as `Map` or `Date`, whose instance is
/// the built-in's cell; a generic class, whose instances wear its
/// specializations' rows): the walk, tracking struct types, never
/// sees them leave, so its adapter column stays.
fn adapter_judged(cl: &ClassLayoutMeta) -> bool {
    !cl.field_metadata.is_empty()
}

/// The struct types the scanned bodies let escape, each with the
/// first reason found.
struct Judgment<'m> {
    module: &'m Module,
    escaped: HashMap<u32, String>,
}

impl<'m> Judgment<'m> {
    fn new(module: &'m Module) -> Self {
        Judgment {
            module,
            escaped: HashMap::new(),
        }
    }

    fn scan(&mut self, funcs: impl Iterator<Item = &'m Function>) {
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
    fn viewed_rows(&self) -> Vec<bool> {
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
    fn finish(&self, kept: Vec<bool>, funcs: impl Iterator<Item = &'m Function>) -> Vec<bool> {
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
            _ if !crate::cmd_build_elide_class::class_cells_stay_private(module) => {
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
/// offset order. A row without field metadata answers yes.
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
