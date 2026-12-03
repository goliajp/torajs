//! Live-atom dump of the dead-strip closure, gated on
//! `TORAJS_LINK_DEADSTRIP_LIVEDUMP` under the
//! `TORAJS_LINK_DEADSTRIP_DIAG` report; zero effect on emitted bytes.

use crate::dead_strip_reach::{ReachResult, trim16};

/// Live-atom dump: for each member whose name contains one of
/// `pats`, print every LIVE atom as `size sect symbol` — the raw
/// input a per-function census groups into families. The report
/// above stops at member granularity; a WHO census needs a target
/// pattern in hand. This is the middle view: what exactly is alive
/// inside one member, symbol by symbol.
pub(crate) fn render_live_dump(r: &ReachResult<'_>, pats: &[String]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for m in r.members.values() {
        if !pats.iter().any(|p| m.member_name.contains(p)) {
            continue;
        }
        for (si, sa) in m.sections().enumerate() {
            let sname = String::from_utf8_lossy(trim16(&sa.sectname)).into_owned();
            let snum = si + 1;
            for (&(s, e), &live) in sa.atoms.iter().zip(sa.live) {
                if !live {
                    continue;
                }
                let sym = m
                    .nlist
                    .iter()
                    .filter(|n| {
                        n.n_type & 0x0e == 0x0e && n.n_sect as usize == snum && n.n_value <= s
                    })
                    .max_by_key(|n| n.n_value)
                    .map(|n| n.name_str())
                    .unwrap_or("+gap");
                let _ = writeln!(
                    out,
                    "[deadstrip-live] {} {} {} {}",
                    m.member_name,
                    e - s,
                    sname,
                    sym
                );
            }
        }
    }
    out
}
