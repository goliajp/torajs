//! The link's elide over this format's section closure: the fix-point
//! the Mach-O dead-strip runs too (`dead_strip_elide_judge`), each
//! probe a [`reach`](super::reach::reach) of the user functions with
//! the shapes assumed.
//!
//! A guard's evidence is section liveness: rustc puts every function
//! in a section of its own, so a live text section is a live function
//! the way a live atom is one in a Mach-O member.

use crate::symbol::lt::CompiledFunction;

use super::ElfLinkError;
use super::pool::Pool;
use super::reach::{Live, reach};
use super::user::UserNames;
use crate::dead_strip_elide::Guard;
use crate::dead_strip_elide_columns::Columns;
use crate::dead_strip_elide_judge::{ElideProbe, elide_wanted, guard_list, judge};
use crate::dead_strip_elide_patch::ShapePatcher;
use crate::dead_strip_elide_work::Assumed;
use crate::format::Elf64;
use crate::link_config::LinkConfig;
use crate::member_record::{SectionKind, SymbolPlace};

/// The shapes `cfg` can assume, judged against `pool`: `None` when
/// none survives (or `TORAJS_LINK_ELIDE=0`), and the program as it
/// links otherwise.
pub(super) fn judge_elide(
    cfg: &LinkConfig<Elf64>,
    pool: &Pool<'_>,
    patch: ShapePatcher,
) -> Result<Option<Assumed>, ElfLinkError> {
    let input = cfg.elide_input(patch);
    if !elide_wanted(&input) {
        return Ok(None);
    }
    let diag = std::env::var_os("TORAJS_LINK_ELIDE_DIAG").is_some();
    let columns = Columns::guards::<Elf64>();
    let guards = guard_list(&input, &columns);
    let mut probe = ElfProbe {
        cfg,
        pool,
        guards: &guards,
        live: None,
        failed: None,
    };
    let judged = judge(&input, &guards, &mut probe, diag);
    // a closure that does not resolve fails the link as itself, not as
    // the judgment's message
    let judged = judged.map_err(|m| probe.failed.take().unwrap_or(ElfLinkError::Elide(m)))?;
    Ok(judged.map(|j| j.assumed))
}

/// The ELF closure: the live sections the user fns reach.
struct ElfProbe<'c, 'p, 'g> {
    cfg: &'c LinkConfig<Elf64>,
    pool: &'c Pool<'p>,
    guards: &'g [&'g Guard],
    live: Option<Live<'p>>,
    failed: Option<ElfLinkError>,
}

impl ElideProbe for ElfProbe<'_, '_, '_> {
    fn shadows_unreferenced(&self) -> bool {
        false
    }

    fn probe(&mut self, funcs: &[CompiledFunction]) -> Result<(), String> {
        let user = UserNames::collect(self.cfg, funcs);
        match reach(self.cfg.entry.spelled(), funcs, self.pool, &user) {
            Ok(live) => {
                self.live = Some(live);
                Ok(())
            }
            Err(e) => {
                let message = e.to_string();
                self.failed = Some(e);
                Err(message)
            }
        }
    }

    fn live(&mut self, open: &[usize]) -> Vec<bool> {
        let live = self.live.as_ref().expect("a probe ran");
        let guard = |g: usize| guard_live(self.pool, live, self.guards[g]);
        open.iter().map(|&g| guard(g)).collect()
    }

    fn runtime_calls(&self, sym: &str) -> bool {
        let live = self.live.as_ref().expect("a probe ran");
        live.user_refs.contains(sym.as_bytes())
    }

    fn explain(&self, _g: usize) -> String {
        String::new()
    }
}

/// Is `guard`'s evidence live in `live`? `Member`: a live text section
/// of a member whose name starts with the prefix, unless every symbol
/// the section defines is an ignored one. `Symbols`: a live text
/// section holding the definition one of the names resolves to.
fn guard_live(pool: &Pool<'_>, live: &Live<'_>, guard: &Guard) -> bool {
    let text = |m: u32, o: u32| {
        pool.section(m, o)
            .is_some_and(|s| s.kind == SectionKind::Text)
    };
    match guard {
        Guard::Member { prefix, ignore } => {
            let named: Vec<bool> = (0..pool.members.len() as u32)
                .map(|m| pool.member_name(m).starts_with(&**prefix))
                .collect();
            live.sections
                .iter()
                .any(|&(m, o)| named[m as usize] && text(m, o) && !only_ignored(pool, m, o, ignore))
        }
        Guard::Symbols(names) => names.iter().any(|n| {
            pool.find(n.spelled().as_bytes())
                .is_some_and(|r| match pool.symbol(r).place {
                    SymbolPlace::Section { ordinal, .. } => {
                        live.holds(r.member, ordinal) && text(r.member, ordinal)
                    }
                    _ => false,
                })
        }),
    }
}

/// Whether section `o` of member `m` defines a symbol and every one it
/// defines is in `ignore`. Mapping symbols (`$x`, `$d`) and the
/// section's own unnamed row say nothing about what the code is.
fn only_ignored(pool: &Pool<'_>, m: u32, o: u32, ignore: &[crate::symbol::Symbol]) -> bool {
    let mut any = false;
    for s in &pool.members[m as usize].symbols {
        let here = matches!(s.place, SymbolPlace::Section { ordinal, .. } if ordinal == o);
        if !here || s.name.is_empty() || s.name.starts_with(b"$") {
            continue;
        }
        if !ignore.iter().any(|i| i.spelled().as_bytes() == s.name) {
            return false;
        }
        any = true;
    }
    any
}
