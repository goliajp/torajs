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

use crate::symbol::lt::CompiledFunction;

use crate::archives_merge::reloc_target_name;
use crate::dead_strip_elide::Guard;
use crate::dead_strip_elide_columns::{Columns, columns_present};
use crate::dead_strip_elide_work::{Assumed, ElideInput, StubShape, Working};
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
/// the closure of exactly that shape.
pub(crate) struct Judged {
    pub(crate) assumed: Assumed,
    pub(crate) last_is_final: bool,
}

/// Every guard the judgment asks, in the order the fix-point walks
/// its flags: the sites', the stubs', then the two columns'.
pub(crate) fn guard_list<'g>(cfg: &ElideInput<'g>, columns: &'g [Guard; 2]) -> Vec<&'g Guard> {
    let sites = cfg.elidable_sites.iter().map(|s| &s.guard);
    let stubs = cfg.guarded_stubs.iter().map(|s| &*s.guard);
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
///
/// Where the format shadows with a bare name, an applied stub enters
/// a probe as its bare name until some probe finds it called, and as
/// its code from then on: a stub nothing live calls links as the bare
/// name, so the code of one is never part of the world the guards are
/// judged against, and the last probe's closure is the closure of what
/// links. Being called only grows with the world, so the fix-point
/// still converges. A format whose closure does not count a bare name
/// as a definition probes every applied stub as its code and links
/// only the called ones.
pub(crate) fn judge(
    cfg: &ElideInput<'_>,
    guards: &[&Guard],
    probe: &mut dyn ElideProbe,
    diag: bool,
) -> Result<Option<Judged>, String> {
    let present = columns_present(cfg.class_layouts);
    let mut elided = vec![true; cfg.elidable_sites.len()];
    let mut applied = vec![true; cfg.guarded_stubs.len()];
    let mut called = vec![false; cfg.guarded_stubs.len()];
    let mut dropped = present;
    let mut work = Working::new(cfg)?;
    let shadows = probe.shadows_unreferenced();
    // a batch of stubs shares one guard, listed side by side: it is
    // asked once, and its answer is every stub's of the batch
    let mut first = Vec::with_capacity(guards.len());
    for g in 0..guards.len() {
        let same = g > 0 && std::ptr::eq(guards[g], guards[g - 1]);
        first.push(if same { first[g - 1] } else { g });
    }
    let mut answer = vec![false; guards.len()];
    loop {
        let mut t = PhaseTimer::start(3);
        let probed = shapes(&applied, if shadows { &called } else { &applied }, true);
        work.assume(cfg, &elided, &probed, dropped, diag)?;
        t.tick("elide_assume");
        probe.probe(&work.funcs)?;
        let cols = [&mut dropped.twin, &mut dropped.adapter];
        let flags = elided.iter_mut().chain(applied.iter_mut()).chain(cols);
        let (open, mut flags): (Vec<usize>, Vec<&mut bool>) =
            flags.enumerate().filter(|g| *g.1).unzip();
        // the guards of one batch close together, so an open guard's
        // first is open and asked
        let asked: Vec<usize> = open.iter().copied().filter(|&g| first[g] == g).collect();
        for (g, live) in asked.iter().zip(probe.live(&asked)) {
            answer[*g] = live;
        }
        for (&g, on) in open.iter().zip(&mut flags) {
            if answer[first[g]] {
                **on = false;
                if diag {
                    eprint!("{}", probe.explain(g));
                }
            }
        }
        let flipped = flags.iter().any(|on| !**on);
        // a stub is called either by a live runtime section or by a
        // user fn's own reloc: the closure env-drop legs are called
        // from synthesized user fns. A world only grows, so a stub a
        // live section calls in a round whose guards flipped is called
        // in the last world too, and its code joins the probe that
        // round runs anyway; the user fns' names are read only once
        // the guards hold
        let fn_named = if flipped {
            BTreeSet::new()
        } else {
            user_fn_reloc_names(&work.funcs)
        };
        let mut widened = false;
        let stubs = cfg.guarded_stubs.iter().zip(&applied).zip(&mut called);
        for ((stub, _), c) in stubs.filter(|s| *s.0.1 && !*s.1) {
            if probe.runtime_calls(stub.sym.spelled()) || fn_named.contains(stub.sym.spelled()) {
                *c = true;
                // the closure's seeds are the names the user fns'
                // relocs carry: code that names only names some fn
                // already names leaves it as it is
                let relocs = stub.code.relocs.iter();
                let mut names = relocs.filter_map(|r| reloc_target_name(&r.kind));
                widened |= names.any(|n| !fn_named.contains(n));
            }
        }
        // a newly called stub's code joins the world only where the
        // probe ran on bare names
        if !flipped && (!widened || !shadows) {
            break;
        }
    }
    let unreferenced: Vec<bool> = (applied.iter().zip(&called))
        .map(|(a, c)| *a && !*c)
        .collect();
    if diag {
        let column_guards = [guards[guards.len() - 2], guards[guards.len() - 1]];
        let shown = shapes(&applied, &called, true);
        print_verdicts(cfg, (&elided, &shown), present, dropped, column_guards);
    }
    let stubs = shapes(&applied, &called, shadows);
    let none = |s: &StubShape| *s == StubShape::Off;
    if !elided.contains(&true) && stubs.iter().all(none) && !dropped.any() {
        return Ok(None);
    }
    let assumed = work.finish(cfg, &elided, &stubs, dropped)?;
    Ok(Some(Judged {
        assumed,
        last_is_final: shadows || !unreferenced.contains(&true),
    }))
}

/// Each stub's shape: its code once called, its bare name while
/// applied and uncalled (with `names`; otherwise left out).
fn shapes(applied: &[bool], called: &[bool], names: bool) -> Vec<StubShape> {
    let shape = |(&a, &c): (&bool, &bool)| match (a, c) {
        (true, true) => StubShape::Body,
        (true, false) if names => StubShape::Name,
        _ => StubShape::Off,
    };
    applied.iter().zip(called).map(shape).collect()
}

/// `TORAJS_LINK_ELIDE_DIAG`: what the judgment decided for each site,
/// stub and column.
fn print_verdicts(
    cfg: &ElideInput<'_>,
    (elided, stubs): (&[bool], &[StubShape]),
    present: Columns,
    dropped: Columns,
    [twin_guard, adapter_guard]: [&Guard; 2],
) {
    for (site, &e) in cfg.elidable_sites.iter().zip(elided) {
        let verdict = if e { "ELIDED" } else { "KEPT" };
        let (func, shape, guard) = (&site.func, &site.shape, &site.guard);
        eprintln!("elide: {func}{shape} guard={guard} -> {verdict}");
    }
    for (stub, shape) in cfg.guarded_stubs.iter().zip(stubs) {
        let verdict = match shape {
            StubShape::Body => "APPLIED",
            StubShape::Name => "UNREFERENCED",
            StubShape::Off => "DROPPED",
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
    funcs
        .iter()
        .filter(|f| !f.bytes.is_empty())
        .flat_map(|f| f.relocs.iter())
        .filter_map(|r| reloc_target_name(&r.kind))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dead_strip_elide::{GuardedStub, StubCode};
    use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
    use torajs_codegen::frame::FrameLayout;

    /// What one probe was handed: each fn's name and whether it has
    /// code.
    type Seen = Vec<(String, bool)>;

    /// A closure in which every guard asked answers `live` (the ones
    /// at `live_at` always live) and the runtime calls the names in
    /// `calls` once a probe defines them.
    struct Fake {
        shadows: bool,
        live: bool,
        live_at: &'static [usize],
        calls: &'static [&'static str],
        seen: Vec<Seen>,
        asked: Vec<Vec<usize>>,
    }

    impl ElideProbe for Fake {
        fn shadows_unreferenced(&self) -> bool {
            self.shadows
        }
        fn probe(&mut self, funcs: &[CompiledFunction]) -> Result<(), String> {
            let seen = funcs
                .iter()
                .map(|f| (f.name.to_string(), !f.bytes.is_empty()));
            self.seen.push(seen.collect());
            Ok(())
        }
        fn live(&mut self, open: &[usize]) -> Vec<bool> {
            self.asked.push(open.to_vec());
            let live = |g: &usize| self.live || self.live_at.contains(g);
            open.iter().map(live).collect()
        }
        fn runtime_calls(&self, sym: &str) -> bool {
            let defined = self.seen.last().expect("a probe ran");
            self.calls.contains(&sym) && defined.iter().any(|(n, _)| n == sym)
        }
        fn explain(&self, _g: usize) -> String {
            String::new()
        }
    }

    fn call(target: &str) -> Vec<Reloc> {
        vec![Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol(target)),
            },
        }]
    }

    /// A stub whose code calls `target`.
    fn stub(sym: &'static str, target: &str) -> GuardedStub {
        let code = StubCode {
            bytes: 0x9400_0000u32.to_le_bytes().to_vec(),
            relocs: call(target),
            frame: FrameLayout::leaf_no_spill(),
        };
        GuardedStub::new(
            crate::symbol::test_function(sym),
            code,
            Guard::Symbols(Vec::new()),
        )
    }

    /// `_main_user` calls `_puts`; the stub `_called`, which the
    /// runtime calls, calls `pad`.
    fn run(shadows: bool, pad: &str) -> (Judged, Vec<Seen>) {
        let stubs = [stub("_unused", "_pad"), stub("_called", pad)];
        let (judged, probe) = judge_with(&stubs, shadows, false);
        (judged.unwrap(), probe.seen)
    }

    /// The judgment of `stubs` over a `_main_user` that calls `_puts`.
    fn judge_with(stubs: &[GuardedStub], shadows: bool, live: bool) -> (Option<Judged>, Fake) {
        judge_at(stubs, shadows, live, &[])
    }

    /// [`judge_with`], the guards at `live_at` live as well.
    fn judge_at(
        stubs: &[GuardedStub],
        shadows: bool,
        live: bool,
        live_at: &'static [usize],
    ) -> (Option<Judged>, Fake) {
        let main = CompiledFunction {
            name: crate::symbol::test_function("_main_user"),
            bytes: 0x9400_0000u32.to_le_bytes().to_vec(),
            relocs: call("_puts"),
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };
        let funcs = [main];
        let input = ElideInput {
            funcs: &funcs,
            entry: "_main_user",
            elidable_sites: &[],
            guarded_stubs: stubs,
            class_layouts: &[],
            vtable_globals: &[],
            fn_name_globals: &[],
            patch: crate::dead_strip_elide_patch::patch_arm64,
        };
        let columns = Columns::guards::<crate::format::MachO>();
        let guards = guard_list(&input, &columns);
        let mut probe = Fake {
            shadows,
            live,
            live_at,
            calls: &["_called"],
            seen: Vec::new(),
            asked: Vec::new(),
        };
        let judged = judge(&input, &guards, &mut probe, false).unwrap();
        (judged, probe)
    }

    #[test]
    fn a_batch_sharing_one_guard_asks_it_once() {
        let mut stubs = vec![stub("_a", "_pad")];
        stubs.push(GuardedStub {
            sym: crate::symbol::test_function("_b"),
            ..stubs[0].clone()
        });
        stubs.push(stub("_c", "_pad"));
        let (judged, probe) = judge_with(&stubs, true, true);
        // the second probe sees the shape with every stub dropped
        assert_eq!(probe.asked, [vec![0, 2], vec![]]);
        assert!(judged.is_none(), "_b took _a's answer and dropped with it");
    }

    fn named(n: &str, code: bool) -> (String, bool) {
        (n.to_string(), code)
    }

    fn linked(judged: &Judged) -> Seen {
        let funcs = judged.assumed.funcs.iter();
        funcs
            .map(|f| named(f.name.spelled(), !f.bytes.is_empty()))
            .collect()
    }

    #[test]
    fn an_uncalled_stub_is_probed_and_linked_as_its_name_only() {
        let (judged, seen) = run(true, "_pad");
        let main = named("_main_user", true);
        let last = vec![
            main.clone(),
            named("_called", true),
            named("_unused", false),
        ];
        assert_eq!(
            seen,
            [
                vec![main, named("_unused", false), named("_called", false)],
                last.clone(),
            ]
        );
        assert!(judged.last_is_final, "the last probe saw what links");
        assert_eq!(linked(&judged), last);
    }

    #[test]
    fn called_code_naming_only_what_is_named_needs_no_second_probe() {
        let (judged, seen) = run(true, "_puts");
        let main = named("_main_user", true);
        let first = vec![
            main.clone(),
            named("_unused", false),
            named("_called", false),
        ];
        assert_eq!(seen, [first]);
        assert!(judged.last_is_final, "the seeds did not change");
        let last = [main, named("_called", true), named("_unused", false)];
        assert_eq!(linked(&judged), last);
    }

    /// `_called` is found called in the round that un-applies `_gone`,
    /// so its code joins the probe that round runs anyway.
    #[test]
    fn a_stub_called_in_a_round_a_guard_flips_needs_no_extra_probe() {
        let stubs = [stub("_called", "_pad"), stub("_gone", "_pad")];
        let (judged, probe) = judge_at(&stubs, true, false, &[1]);
        let main = named("_main_user", true);
        let last = vec![main.clone(), named("_called", true)];
        let first = vec![main, named("_called", false), named("_gone", false)];
        assert_eq!(probe.seen, [first, last.clone()]);
        let judged = judged.unwrap();
        assert!(judged.last_is_final, "the last probe saw what links");
        assert_eq!(linked(&judged), last);
    }

    #[test]
    fn without_name_shadows_every_applied_stub_is_probed_as_code() {
        let (judged, seen) = run(false, "_pad");
        let main = named("_main_user", true);
        let all = vec![main.clone(), named("_unused", true), named("_called", true)];
        assert_eq!(seen, [all]);
        assert!(!judged.last_is_final);
        assert_eq!(linked(&judged), [main, named("_called", true)]);
    }
}
