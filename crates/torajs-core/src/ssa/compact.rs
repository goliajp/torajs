//! Dropping the declarations nothing in the module names, before the
//! optimizer and the code generator walk the function list.
//!
//! Lowering declares the runtime's whole surface up front, close to a
//! thousand functions without a body, and a program calls a few dozen
//! of them. Every later stage pays per slot: name tables, per-function
//! fact vectors, an empty compiled function and a link-side filter each.
//! A declaration no instruction, side table or name lookup can reach is
//! removed here and every `FuncId` renumbered.
//!
//! A declaration stays when an instruction of a body names it (`Call`,
//! `FnAddr`, `BoxedEntryAddr`, a `__torajs_fn_<i>` / `__torajs_boxed_<i>`
//! alias or its own name in a `GlobalRef`), when a side table of the
//! module holds its id, or when its name is in `keep`: the functions
//! a later stage looks up by name and may start calling. Functions with
//! a body always stay, in their order, so the code emitted for them and
//! the link's layout do not change.
//!
//! [`set_diag`] makes the removed names answerable by [`was_removed`],
//! so a lookup by name that finds nothing can tell it asked for one.

use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use super::id_hash::HashSet;
use super::{FuncId, Function, GlobalTarget, InstKind, Module};

const FN_ADDR_ALIAS_PREFIXES: [&str; 2] = ["__torajs_fn_", "__torajs_boxed_"];

static DIAG: AtomicBool = AtomicBool::new(false);

thread_local! {
    static REMOVED: RefCell<HashSet<String>> = RefCell::new(HashSet::default());
}

/// Remember the names [`compact_declarations`] removes on this thread,
/// for [`was_removed`].
pub fn set_diag(on: bool) {
    DIAG.store(on, Ordering::Relaxed);
}

/// Whether diagnostics are on and the last compaction on this thread
/// removed a declaration named `name`.
pub fn was_removed(name: &str) -> bool {
    DIAG.load(Ordering::Relaxed) && REMOVED.with_borrow(|r| r.contains(name))
}

/// Remove every declaration nothing names (module doc) and renumber
/// the rest, handing each removed declaration to `removed` in order:
/// freeing them one by one costs more than the rest of this, and a
/// compiler about to exit may rather keep them. Answers how many went.
pub fn compact_declarations(
    module: &mut Module,
    keep: &[&str],
    mut removed: impl FnMut(Function),
) -> usize {
    let n = module.funcs.len();
    let mut kept: Vec<bool> = module.funcs.iter().map(|f| !f.is_declaration()).collect();
    let mut named: HashSet<Cow<'_, str>> = keep.iter().copied().map(Cow::Borrowed).collect();
    for inst in module
        .funcs
        .iter()
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.insts)
    {
        match &inst.kind {
            InstKind::Call(t, _) => kept[t.fid().0 as usize] = true,
            InstKind::FnAddr(g)
            | InstKind::BoxedEntryAddr(g)
            | InstKind::GlobalRef(GlobalTarget::FnAddr(g) | GlobalTarget::BoxedEntry(g)) => {
                kept[g.0 as usize] = true;
            }
            InstKind::GlobalRef(target) => {
                let name = target.legacy_name();
                if let Some((_, i)) = alias_index(&name) {
                    if let Some(k) = kept.get_mut(i) {
                        *k = true;
                    }
                } else {
                    named.insert(name);
                }
            }
            _ => {}
        }
    }
    for (k, f) in kept.iter_mut().zip(&module.funcs) {
        *k = *k || named.contains(f.name.as_str());
    }
    each_side_fid(module, &mut |f| kept[f.0 as usize] = true);
    if kept.iter().all(|&k| k) {
        return 0;
    }
    #[cfg(debug_assertions)]
    let before = targets(module);
    let mut remap = vec![u32::MAX; n];
    let mut next = 0u32;
    for (r, _) in remap.iter_mut().zip(&kept).filter(|(_, k)| **k) {
        *r = next;
        next += 1;
    }
    let diag = DIAG.load(Ordering::Relaxed);
    let mut gone: HashSet<String> = HashSet::default();
    let funcs = std::mem::take(&mut module.funcs);
    module.funcs.reserve(next as usize);
    for (f, k) in funcs.into_iter().zip(&kept) {
        if *k {
            module.funcs.push(f);
        } else {
            if diag {
                gone.insert(f.name.to_string());
            }
            removed(f);
        }
    }
    renumber(module, &remap);
    #[cfg(debug_assertions)]
    debug_assert_eq!(
        before,
        targets(module),
        "a renumbered id names another function"
    );
    if diag {
        REMOVED.with_borrow_mut(|r| *r = gone);
    }
    n - next as usize
}

/// Point every id and alias at the function's new index `remap[old]`.
fn renumber(module: &mut Module, remap: &[u32]) {
    let blocks = module.funcs.iter_mut().flat_map(|f| &mut f.blocks);
    for inst in blocks.flat_map(|b| &mut b.insts) {
        match &mut inst.kind {
            InstKind::Call(t, _) => t.renumber(|g| g.0 = remap[g.0 as usize]),
            InstKind::FnAddr(g)
            | InstKind::BoxedEntryAddr(g)
            | InstKind::GlobalRef(GlobalTarget::FnAddr(g) | GlobalTarget::BoxedEntry(g)) => {
                g.0 = remap[g.0 as usize];
            }
            InstKind::GlobalRef(GlobalTarget::Data(name)) => {
                if let Some((prefix, i)) = alias_index(name)
                    && let Some(&j) = remap.get(i)
                    && j as usize != i
                {
                    *name = format!("{prefix}{j}");
                }
            }
            _ => {}
        }
    }
    each_side_fid(module, &mut |f| f.0 = remap[f.0 as usize]);
}

/// The name of every function an id or alias in the module points at,
/// in visit order: equal before and after a renumbering that kept
/// every target.
#[cfg(debug_assertions)]
fn targets(module: &mut Module) -> Vec<String> {
    let n = module.funcs.len();
    let mut ids = Vec::new();
    for inst in module
        .funcs
        .iter()
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.insts)
    {
        match &inst.kind {
            InstKind::Call(t, _) => ids.push(t.fid()),
            InstKind::FnAddr(g)
            | InstKind::BoxedEntryAddr(g)
            | InstKind::GlobalRef(GlobalTarget::FnAddr(g) | GlobalTarget::BoxedEntry(g)) => {
                ids.push(*g);
            }
            InstKind::GlobalRef(GlobalTarget::Data(name)) => {
                if let Some((_, i)) = alias_index(name).filter(|&(_, i)| i < n) {
                    ids.push(FuncId(i as u32));
                }
            }
            _ => {}
        }
    }
    each_side_fid(module, &mut |f| ids.push(*f));
    ids.iter()
        .map(|f| module.func_name(*f).to_string())
        .collect()
}

/// Call `f` on every `FuncId` a side table of the module holds.
fn each_side_fid(module: &mut Module, f: &mut impl FnMut(&mut FuncId)) {
    // every field named: a new one that can hold a FuncId does not
    // compile here until it is renumbered below
    let Module {
        funcs: _,
        program_entry: _,
        class_drop_fns: _,
        kept_fns: _,
        unit_entries: _,
        unit_code: _,
        linked_unit: _,
        vd_binds: _,
        call_holds: _,
        strings: _,
        struct_layouts: _,
        arr_layouts: _,
        signatures: _,
        data_globals: _,
        vtable_globals: _,
        class_layouts: _,
        fn_name_globals: _,
        baked_regex_entries: _,
        suspend_fns: _,
        suspend_runtime: _,
        pins: _,
        pin_regs: _,
        target: _,
        url_inspect_install: _,
        url_params_inspect_install: _,
        blob_inspect_install: _,
        shell_requests: _,
    } = module;
    module.program_entry.iter_mut().for_each(&mut *f);
    module.class_drop_fns.iter_mut().for_each(&mut *f);
    module.kept_fns.iter_mut().for_each(&mut *f);
    module.unit_entries.iter_mut().for_each(&mut *f);
    module.unit_code.iter_mut().for_each(&mut *f);
    module.vd_binds.iter_mut().for_each(|(d, b)| {
        f(d);
        f(b);
    });
    module.call_holds.iter_mut().for_each(|(g, _)| f(g));
    let names = module.fn_name_globals.iter_mut();
    names.for_each(|e| f(&mut e.fn_id));
    for vt in &mut module.vtable_globals {
        vt.fn_ids.iter_mut().flatten().for_each(&mut *f);
    }
    for s in &mut module.suspend_fns {
        for g in [&mut s.wrapper, &mut s.resume, &mut s.drop, &mut s.trace] {
            f(g);
        }
    }
    if let Some(r) = &mut module.suspend_runtime {
        let rt = [&mut r.trace_links, &mut r.obj_alloc, &mut r.obj_drop_sized];
        for g in rt {
            f(g);
        }
        for kernel in [
            &mut r.await_promise,
            &mut r.await_direct,
            &mut r.ret,
            &mut r.throw,
        ] {
            kernel.renumber(&mut *f);
        }
    }
    for m in module.class_layouts.iter_mut().flat_map(|c| &mut c.methods) {
        f(&mut m.adapter_fid);
        m.twin_adapter_fid.iter_mut().for_each(&mut *f);
    }
    for p in &mut module.pins {
        p.cluster.iter_mut().for_each(&mut *f);
        p.entries.iter_mut().for_each(&mut *f);
        p.quiet.iter_mut().for_each(&mut *f);
    }
    let regs = &mut module.pin_regs;
    regs.inner.iter_mut().for_each(&mut *f);
    for (a, b, _) in &mut regs.entries {
        f(a);
        f(b);
    }
    regs.scalars.iter_mut().for_each(|(g, _)| f(g));
}

/// The prefix and index of a `__torajs_fn_<i>` / `__torajs_boxed_<i>`
/// alias, `<i>` spelled as the link spells it (no leading zero).
fn alias_index(name: &str) -> Option<(&'static str, usize)> {
    FN_ADDR_ALIAS_PREFIXES.iter().find_map(|p| {
        let digits = name.strip_prefix(p)?;
        let i = digits.parse::<usize>().ok()?;
        (i.to_string() == digits).then_some((*p, i))
    })
}

#[cfg(test)]
#[path = "compact_tests.rs"]
mod tests;
