//! The elide's fix-point, the same for every format: start with every
//! site elided, every stub applied and every judged column dropped;
//! probe the closure of that shape and un-assume each shape whose
//! guard came back live; repeat until nothing changes. Un-assuming
//! only grows the world, so it converges, and every surviving verdict
//! was checked against a world holding everything the artifact will
//! hold (module doc in `dead_strip_elide`).
//!
//! What a closure is and what makes a guard live is the format's: an
//! [`ElideProbe`] answers both.

use std::collections::BTreeSet;

use torajs_codegen::CompiledFunction;
use torajs_codegen::frame::FrameLayout;

use crate::dead_strip_elide::Guard;
use crate::dead_strip_elide_columns::{Columns, columns_present};
use crate::dead_strip_elide_work::{Assumed, ElideInput, Working};
use crate::phase_timer::PhaseTimer;

/// One format's closure, asked once per round of the fix-point. The
/// guards are named by their index in [`guard_list`]'s order.
pub(crate) trait ElideProbe {
    /// Whether an applied stub nothing live calls still goes into the
    /// link as an empty user fn, so its name keeps shadowing the
    /// runtime's definition. A Mach-O closure is member-level: dead
    /// atoms of a pulled member still import the stub's name, and
    /// without a user definition they pull the member that defines it.
    /// An ELF closure follows only live sections' relocations, so a
    /// name nothing live calls is never resolved and needs no shadow.
    fn shadows_unreferenced(&self) -> bool;
    /// Compute the closure of `funcs`, the user fns one round assumed;
    /// the later questions read this closure until the next probe.
    /// Its phase ticks (`TORAJS_TIME_PHASES`) are its own.
    fn probe(&mut self, funcs: &[CompiledFunction]) -> Result<(), String>;
    /// Whether each guard of `open` is live in the closure, in `open`'s
    /// order. `open` only shrinks from one round to the next.
    fn live(&mut self, open: &[usize]) -> Vec<bool>;
    /// Whether a live runtime section of the closure calls `sym`.
    fn runtime_calls(&self, sym: &str) -> bool;
    /// `TORAJS_LINK_ELIDE_DIAG`: why guard `g` is live in the closure.
    fn explain(&self, g: usize) -> String;
}

/// What the judgment assumed, and whether the probe's last closure is
/// the closure of exactly that shape (no applied stub dropped out
/// after it).
pub(crate) struct Judged {
    pub(crate) assumed: Assumed,
    pub(crate) last_is_final: bool,
}

/// Every guard the judgment asks, in the order the fix-point walks
/// its flags: the sites', the stubs', then the two columns'.
pub(crate) fn guard_list<'g>(cfg: &ElideInput<'g>, columns: &'g [Guard; 2]) -> Vec<&'g Guard> {
    let sites = cfg.elidable_sites.iter().map(|s| &s.guard);
    let stubs = cfg.guarded_stubs.iter().map(|s| &s.guard);
    sites.chain(stubs).chain(columns).collect()
}

/// Whether `cfg` offers the judgment anything, and the elide is not
/// turned off (`TORAJS_LINK_ELIDE=0`, A/B pricing).
pub(crate) fn elide_wanted(cfg: &ElideInput<'_>) -> bool {
    let offered = !cfg.elidable_sites.is_empty()
        || !cfg.guarded_stubs.is_empty()
        || columns_present(cfg.class_layouts).any();
    offered && std::env::var_os("TORAJS_LINK_ELIDE").is_none_or(|v| v != "0")
}

/// Run the fix-point over `cfg`'s sites, stubs and columns, whose
/// guards are `guards` ([`guard_list`]); `None` when nothing survives.
pub(crate) fn judge(
    cfg: &ElideInput<'_>,
    guards: &[&Guard],
    probe: &mut dyn ElideProbe,
    diag: bool,
) -> Result<Option<Judged>, String> {
    let present = columns_present(cfg.class_layouts);
    let mut elided = vec![true; cfg.elidable_sites.len()];
    let mut applied = vec![true; cfg.guarded_stubs.len()];
    let mut dropped = present;
    let mut work = Working::new(cfg)?;
    let referenced = loop {
        let mut t = PhaseTimer::start(3);
        work.assume(cfg, &elided, &applied, dropped, diag)?;
        t.tick("elide_assume");
        probe.probe(&work.funcs)?;
        let cols = [&mut dropped.twin, &mut dropped.adapter];
        let flags = elided.iter_mut().chain(applied.iter_mut()).chain(cols);
        let (open, mut flags): (Vec<usize>, Vec<&mut bool>) =
            flags.enumerate().filter(|g| *g.1).unzip();
        let live = probe.live(&open);
        for ((&g, on), live) in open.iter().zip(&mut flags).zip(live) {
            if live {
                **on = false;
                if diag {
                    eprint!("{}", probe.explain(g));
                }
            }
        }
        if !flags.iter().any(|on| !**on) {
            // a stub is called either by a live runtime section or by
            // a user fn's own reloc: the closure env-drop legs are
            // called from synthesized user fns
            let fn_named = user_fn_reloc_names(&work.funcs);
            let stubs = cfg.guarded_stubs.iter();
            let called = |s: &str| probe.runtime_calls(s) || fn_named.contains(s);
            break Vec::from_iter(stubs.map(|s| called(&s.sym)));
        }
    };
    let unreferenced: Vec<bool> = (applied.iter().zip(&referenced))
        .map(|(a, r)| *a && !*r)
        .collect();
    for (a, r) in applied.iter_mut().zip(&referenced) {
        *a = *a && *r;
    }
    if diag {
        let column_guards = [guards[guards.len() - 2], guards[guards.len() - 1]];
        print_verdicts(
            cfg,
            (&elided, &applied, &unreferenced),
            present,
            dropped,
            column_guards,
        );
    }
    let shadow = probe.shadows_unreferenced() && unreferenced.contains(&true);
    if !elided.contains(&true) && !applied.contains(&true) && !shadow && !dropped.any() {
        return Ok(None);
    }
    let mut assumed = work.finish(cfg, &elided, &applied, dropped)?;
    if probe.shadows_unreferenced() {
        // an empty user fn: no bytes, no symtab row, only the name
        for (stub, _) in cfg.guarded_stubs.iter().zip(&unreferenced).filter(|u| *u.1) {
            assumed.funcs.push(CompiledFunction {
                name: stub.sym.to_string(),
                bytes: Vec::new(),
                relocs: Vec::new(),
                frame: FrameLayout::leaf_no_spill(),
                exported: true,
            });
        }
    }
    Ok(Some(Judged {
        assumed,
        last_is_final: !unreferenced.contains(&true),
    }))
}

/// `TORAJS_LINK_ELIDE_DIAG`: what the judgment decided for each site,
/// stub and column.
fn print_verdicts(
    cfg: &ElideInput<'_>,
    (elided, applied, unreferenced): (&[bool], &[bool], &[bool]),
    present: Columns,
    dropped: Columns,
    [twin_guard, adapter_guard]: [&Guard; 2],
) {
    for (site, &e) in cfg.elidable_sites.iter().zip(elided) {
        let verdict = if e { "ELIDED" } else { "KEPT" };
        let (func, shape, guard) = (&site.func, &site.shape, &site.guard);
        eprintln!("elide: {func}{shape} guard={guard} -> {verdict}");
    }
    let stubs = cfg.guarded_stubs.iter().zip(applied).zip(unreferenced);
    for ((stub, &a), &u) in stubs {
        let verdict = match (a, u) {
            (true, _) => "APPLIED",
            (false, true) => "UNREFERENCED",
            (false, false) => "DROPPED",
        };
        eprintln!("stub: {} guard={} -> {verdict}", stub.sym, stub.guard);
    }
    for (on, is, name, guard) in [
        (present.twin, dropped.twin, "twin", twin_guard),
        (present.adapter, dropped.adapter, "adapter", adapter_guard),
    ] {
        if on {
            let verdict = if is { "DROPPED" } else { "KEPT" };
            eprintln!("{name}-column: guard={guard} -> {verdict}");
        }
    }
}

/// Every symbol name a non-empty user fn's relocs carry.
pub(crate) fn user_fn_reloc_names(funcs: &[CompiledFunction]) -> BTreeSet<&str> {
    use torajs_codegen::reloc::{CallTarget, RelocKind};
    funcs
        .iter()
        .filter(|f| !f.bytes.is_empty())
        .flat_map(|f| f.relocs.iter())
        .filter_map(|r| match &r.kind {
            RelocKind::CallSite {
                target: CallTarget::Extern(name),
            } => Some(name.as_str()),
            RelocKind::CallSite { .. } => None,
            RelocKind::Page21 { target_sym }
            | RelocKind::PageOff12 { target_sym }
            | RelocKind::Pc32 { target_sym }
            | RelocKind::AbsPtr64 { target_sym } => Some(target_sym.as_str()),
        })
        .collect()
}
