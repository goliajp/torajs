//! What `TORAJS_DROP_PROOF_STATS` prints of one settle: the verdict
//! per hooked sid, whether it is a class or a shape, and every inline
//! test with how many were settled or routed.

use std::collections::HashMap;

use crate::ssa_lower_emit_drop_value::class_drop_fill::DropHooks;

use super::{InlineSite, Verdict};

pub(in crate::ssa_lower_pass_2_5) fn on() -> bool {
    std::env::var_os("TORAJS_DROP_PROOF_STATS").is_some()
}

/// `settled`: the release-fn tests, the inline tests fixed, and the
/// buffer-flag tests routed past on the bagless side.
pub(super) fn print(
    hooks: &DropHooks,
    verdicts: &HashMap<u32, (Verdict, bool)>,
    sites: &[InlineSite],
    (n, m, r): (usize, usize, usize),
) {
    let kind = |sid: &u32| match hooks.class_sids.contains(sid) {
        true => "class",
        false => "shape",
    };
    let mut v: Vec<_> = (verdicts.iter())
        .filter(|(_, (_, hooked))| *hooked)
        .collect();
    v.sort_unstable_by_key(|(sid, _)| **sid);
    for (sid, (v, _)) in v {
        let kind = kind(sid);
        eprintln!(
            "[drop_proof] sid {sid} {kind}: sealed {} closed {} unwidened {} quiet {} defined {} unbuffered {}",
            v.seal.sealed, v.seal.closed, v.seal.unwidened, v.quiet, v.defined, v.unbuffered
        );
    }
    eprintln!("[drop_proof] {n} of {} tests settled", hooks.hooks.len());
    for site in sites {
        let v = &verdicts[&site.sid].0;
        eprintln!(
            "[drop_proof] inline sid {} {} {:?}: sealed {} closed {} leaf cells {}",
            site.sid,
            kind(&site.sid),
            site.ask,
            v.seal.sealed,
            v.seal.closed,
            v.leaf_cells
        );
    }
    eprintln!("[drop_proof] {m} of {} inline tests settled", sites.len());
    eprintln!("[drop_proof] {r} buffer-flag tests skipped on the bagless side");
}
