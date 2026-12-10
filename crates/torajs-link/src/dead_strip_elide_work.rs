//! The shapes one elide probe assumes: the user fn list with the
//! chosen sites patched, columns dropped and stubs appended.

use crate::symbol::lt::CompiledFunction;

use torajs_codegen::frame::FrameLayout;

use crate::dead_strip_elide::{ElidableSite, GuardedStub};
use crate::dead_strip_elide_columns::{Columns, without_columns};
use crate::dead_strip_elide_patch::{ShapePatcher, site_drops_user_ref, site_fns};
use crate::link_config::{LinkConfig, UserClassLayoutEntry, UserFnNameEntry, UserVtableEntry};
use crate::user_dead_strip;

/// The parts of a link config the elide reads, the same in every
/// format, so the judgment is one piece of code whatever links.
#[derive(Clone, Copy)]
pub(crate) struct ElideInput<'c> {
    pub(crate) funcs: &'c [CompiledFunction],
    pub(crate) entry: &'c str,
    pub(crate) elidable_sites: &'c [ElidableSite],
    pub(crate) guarded_stubs: &'c [GuardedStub],
    pub(crate) class_layouts: &'c [UserClassLayoutEntry],
    pub(crate) vtable_globals: &'c [UserVtableEntry],
    pub(crate) fn_name_globals: &'c [UserFnNameEntry],
    /// Writes an elided site in the user fns' instruction set.
    pub(crate) patch: ShapePatcher,
}

impl<F> LinkConfig<F> {
    /// The elide's view of this config, its sites written by `patch`.
    pub(crate) fn elide_input(&self, patch: ShapePatcher) -> ElideInput<'_> {
        ElideInput {
            funcs: &self.funcs,
            entry: self.entry.spelled(),
            elidable_sites: &self.elidable_sites,
            guarded_stubs: &self.guarded_stubs,
            class_layouts: &self.class_layouts,
            vtable_globals: &self.vtable_globals,
            fn_name_globals: &self.fn_name_globals,
            patch,
        }
    }
}

/// What the judgment assumed: the user fn list with the chosen
/// shapes applied, and the class-layout table with the twin column
/// dropped when that survived (`None` = the caller's table).
pub(crate) struct Assumed {
    pub(crate) funcs: Vec<CompiledFunction>,
    pub(crate) class_layouts: Option<Vec<UserClassLayoutEntry>>,
    /// The fn-name registry with the rows of fns the re-rooting
    /// stripped dropped (`None` = the caller's).
    pub(crate) fn_name_globals: Option<Vec<UserFnNameEntry>>,
}

/// How one guarded stub enters the user fn list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StubShape {
    /// Not applied: the runtime's definition stands.
    Off,
    /// Applied but called by nothing live: an empty user fn, no
    /// bytes and no symtab row, only the name shadowing the runtime's.
    Name,
    /// Applied and called: its code.
    Body,
}

/// The column tables a probe assumed (`None` = the caller's).
type Tables = (
    Option<Vec<UserClassLayoutEntry>>,
    Option<Vec<UserFnNameEntry>>,
);

/// The user fn list the probes of one judgment rewrite. It is copied
/// from the caller's once; each later probe puts back only the code
/// and relocs of the fns the previous one patched or stripped (the
/// only parts either touches), and drops its stubs.
pub(crate) struct Working {
    pub(crate) funcs: Vec<CompiledFunction>,
    /// indices into `funcs` whose code or relocs differ from the
    /// caller's list
    changed: Vec<usize>,
    /// per elidable site, the index into `funcs` of the fn it sits in
    site_fns: Vec<usize>,
}

impl Working {
    pub(crate) fn new(cfg: &ElideInput<'_>) -> Result<Self, String> {
        Ok(Working {
            funcs: cfg.funcs.to_vec(),
            changed: Vec::new(),
            site_fns: site_fns(cfg.funcs, cfg.elidable_sites)?,
        })
    }

    /// `funcs` with the chosen shapes assumed: elided sites patched
    /// (bytes + relocs removed), fns the patched-away fn-address sites
    /// and the blanked columns orphaned stripped, the stubs appended
    /// as `stubs` shapes them, every body before every bare name;
    /// answers the tables with the dropped columns blanked.
    pub(crate) fn assume(
        &mut self,
        cfg: &ElideInput<'_>,
        elided: &[bool],
        stubs: &[StubShape],
        dropped: Columns,
        diag: bool,
    ) -> Result<Tables, String> {
        let funcs = &mut self.funcs;
        funcs.truncate(cfg.funcs.len());
        // every site of one fn records it
        self.changed.sort_unstable();
        self.changed.dedup();
        for i in self.changed.drain(..) {
            funcs[i].bytes.clone_from(&cfg.funcs[i].bytes);
            funcs[i].relocs.clone_from(&cfg.funcs[i].relocs);
        }
        let mut user_ref_dropped = false;
        let sites = cfg.elidable_sites.iter().zip(&self.site_fns);
        for ((site, &i), &e) in sites.zip(elided) {
            if e {
                user_ref_dropped |= site_drops_user_ref(&funcs[i], site);
                (cfg.patch)(&mut funcs[i], &site.shape)?;
                self.changed.push(i);
            }
        }
        let class_layouts = dropped
            .any()
            .then(|| without_columns(cfg.class_layouts, dropped));
        let mut fn_name_globals = None;
        if user_ref_dropped || dropped.any() {
            // The caller ran the user dead-strip over the unpatched list; an adapter
            // whose mints are all gone (or a twin whose row no longer
            // names it, or the class prologue whose one call was assumed
            // away — r505) is dead only now, and its relocs are exactly
            // the seeds the guard must not see.
            let roots = user_dead_strip::table_root_fids_with(
                cfg.vtable_globals,
                class_layouts.as_deref().unwrap_or(cfg.class_layouts),
            );
            if diag {
                let named: Vec<&str> = roots
                    .iter()
                    .filter_map(|&i| funcs.get(i).map(|f| f.name.spelled()))
                    .collect();
                eprintln!(
                    "elide-probe: dropped twin={} adapter={} table roots: {}",
                    dropped.twin,
                    dropped.adapter,
                    named.join(" ")
                );
            }
            let live = user_dead_strip::strip_with_roots(funcs, cfg.entry, &roots, diag);
            // a declaration has no code to strip
            let stripped =
                (live.iter().enumerate()).filter(|&(i, l)| !*l && !cfg.funcs[i].bytes.is_empty());
            self.changed.extend(stripped.map(|l| l.0));
            let mut rows = cfg.fn_name_globals.to_vec();
            user_dead_strip::drop_stripped_fn_name_rows(&mut rows, funcs);
            fn_name_globals = Some(rows);
        }
        let shaped = || cfg.guarded_stubs.iter().zip(stubs);
        for (stub, _) in shaped().filter(|s| *s.1 == StubShape::Body) {
            funcs.push(CompiledFunction {
                name: stub.sym.clone(),
                bytes: stub.code.bytes.clone(),
                relocs: stub.code.relocs.clone(),
                frame: stub.code.frame,
                exported: true,
            });
        }
        for (stub, _) in shaped().filter(|s| *s.1 == StubShape::Name) {
            funcs.push(CompiledFunction {
                name: stub.sym.clone(),
                bytes: Vec::new(),
                relocs: Vec::new(),
                frame: FrameLayout::leaf_no_spill(),
                exported: true,
            });
        }
        Ok((class_layouts, fn_name_globals))
    }

    /// The final shape: [`Self::assume`] without diag, the list
    /// handed over.
    pub(crate) fn finish(
        mut self,
        cfg: &ElideInput<'_>,
        elided: &[bool],
        stubs: &[StubShape],
        dropped: Columns,
    ) -> Result<Assumed, String> {
        let (class_layouts, fn_name_globals) = self.assume(cfg, elided, stubs, dropped, false)?;
        Ok(Assumed {
            funcs: self.funcs,
            class_layouts,
            fn_name_globals,
        })
    }
}
