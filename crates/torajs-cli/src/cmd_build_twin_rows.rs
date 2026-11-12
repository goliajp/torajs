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
//! roads to a prototype ([`crate::cmd_build_twin_rows_judge`]), never has a column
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

use torajs_codegen::CompiledFunction;
use torajs_codegen::frame::FrameLayout;
use torajs_core::ssa::{ClassLayoutMeta, Module, reach};
use torajs_link::format::ObjectFormat;

use crate::cmd_build_glue::Glue;
use crate::cmd_build_twin_rows_judge::Judgment;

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
    let stubs = replacements::<F, I>(&twins_kept, funcs);
    let adapter = (kept.iter().zip(&stubs))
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
/// starts with only the rows it cannot judge ([`judged`]) rooted, scans the reached bodies for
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
    let mut kept: Vec<bool> = module.class_layouts.iter().map(|cl| !judged(cl)).collect();
    for row in (0..n).filter(|&row| kept[row]) {
        walk.keep_row(row);
    }
    let mut scanned = vec![false; module.funcs.len()];
    let mut j = Judgment::new(module);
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
    crate::cmd_build_reach_why::print(module, &walk);
    (kept, walk.live())
}

/// Whether the escape walk can tell that no instance of the row's
/// class reaches the any world. A row without field metadata is a
/// class whose instances are not struct cells of its own layout (a
/// subclass of a built-in such as `Map` or `Date`, whose instance is
/// the built-in's cell; a generic class, whose instances wear its
/// specializations' rows): the walk, tracking struct types, never
/// sees them leave, so both its columns stay: a prototype method face
/// read off such an instance routes a re-bound receiver to the twin.
fn judged(cl: &ClassLayoutMeta) -> bool {
    !cl.field_metadata.is_empty()
}
