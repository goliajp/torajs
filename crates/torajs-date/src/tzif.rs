//! In-house IANA TZif (RFC 8536) v2 reader.
//!
//! Parsed: the "version-2+ data block" (8-byte transition times, their
//! type indices, the `ttinfo` UT-offset table) and the footer's POSIX
//! TZ rule, which governs every instant after the last transition
//! (RFC 8536 §3.3). Leap seconds and designation strings are irrelevant
//! to offset lookup and skipped.

use crate::tz_env::PosixTz;

/// One `ttinfo` record: a UT offset plus its DST flag.
struct TtInfo {
    utoff: i32,
    isdst: bool,
}

/// Parsed timezone: sorted transition instants, the type index each
/// transition switches to, the offset table they index, and the footer
/// rule for instants past the table (`None` when empty or unparseable).
pub struct Tz {
    transitions: Vec<i64>,
    types: Vec<u8>,
    ttinfos: Vec<TtInfo>,
    footer: Option<PosixTz>,
}

const HEADER_LEN: usize = 44;

fn be_u32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn be_i32(b: &[u8], o: usize) -> i32 {
    i32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn be_i64(b: &[u8], o: usize) -> i64 {
    i64::from_be_bytes([
        b[o],
        b[o + 1],
        b[o + 2],
        b[o + 3],
        b[o + 4],
        b[o + 5],
        b[o + 6],
        b[o + 7],
    ])
}

/// The six `u32` counts in a TZif header (offsets 20..44).
struct Counts {
    isutcnt: usize,
    isstdcnt: usize,
    leapcnt: usize,
    timecnt: usize,
    typecnt: usize,
    charcnt: usize,
}

fn parse_counts(b: &[u8], o: usize) -> Option<Counts> {
    if b.len() < o + HEADER_LEN {
        return None;
    }
    Some(Counts {
        isutcnt: be_u32(b, o + 20) as usize,
        isstdcnt: be_u32(b, o + 24) as usize,
        leapcnt: be_u32(b, o + 28) as usize,
        timecnt: be_u32(b, o + 32) as usize,
        typecnt: be_u32(b, o + 36) as usize,
        charcnt: be_u32(b, o + 40) as usize,
    })
}

/// Parse a TZif v2/v3 file into a [`Tz`]. Returns `None` on any
/// malformation (bad magic, version 1 only, truncation) — every field
/// access is bounds-checked first so a corrupt file degrades to "no
/// zone info", never a panic.
pub fn parse_tzif(buf: &[u8]) -> Option<Tz> {
    if buf.len() < HEADER_LEN || &buf[0..4] != b"TZif" {
        return None;
    }
    // version 1 has no 8-byte block; we require v2/v3.
    if buf[4] != b'2' && buf[4] != b'3' {
        return None;
    }

    // header 1 → size of the v1 (4-byte-time) block we skip over.
    let h1 = parse_counts(buf, 0)?;
    let v1_block = h1
        .timecnt
        .checked_mul(4)?
        .checked_add(h1.timecnt)?
        .checked_add(h1.typecnt.checked_mul(6)?)?
        .checked_add(h1.charcnt)?
        .checked_add(h1.leapcnt.checked_mul(8)?)?
        .checked_add(h1.isstdcnt)?
        .checked_add(h1.isutcnt)?;

    // header 2 (the v2 block) starts after header1 + v1 block.
    let h2_off = HEADER_LEN.checked_add(v1_block)?;
    if buf.len() < h2_off + HEADER_LEN || &buf[h2_off..h2_off + 4] != b"TZif" {
        return None;
    }
    let h2 = parse_counts(buf, h2_off)?;
    if h2.typecnt == 0 {
        return None;
    }

    // v2 body: 8-byte transition times, then 1-byte type indices, then
    // the 6-byte ttinfo records. Bounds-check the whole span up front.
    let body = h2_off + HEADER_LEN;
    let trans_bytes = h2.timecnt.checked_mul(8)?;
    let tt_bytes = h2.typecnt.checked_mul(6)?;
    let tt_off = body.checked_add(trans_bytes)?.checked_add(h2.timecnt)?;
    let need = tt_off.checked_add(tt_bytes)?;
    if buf.len() < need {
        return None;
    }

    let mut transitions = Vec::with_capacity(h2.timecnt);
    for i in 0..h2.timecnt {
        transitions.push(be_i64(buf, body + i * 8));
    }
    let idx_off = body + trans_bytes;
    let mut types = Vec::with_capacity(h2.timecnt);
    for i in 0..h2.timecnt {
        types.push(buf[idx_off + i]);
    }
    let mut ttinfos = Vec::with_capacity(h2.typecnt);
    for i in 0..h2.typecnt {
        let o = tt_off + i * 6;
        ttinfos.push(TtInfo {
            utoff: be_i32(buf, o),
            isdst: buf[o + 4] != 0,
        });
    }

    // the footer `\n<rule>\n` follows the rest of the v2 block: the
    // designations, the 12-byte leap records and the two indicator arrays
    let footer = need
        .checked_add(h2.charcnt)
        .and_then(|o| o.checked_add(h2.leapcnt.checked_mul(12)?))
        .and_then(|o| o.checked_add(h2.isstdcnt)?.checked_add(h2.isutcnt))
        .and_then(|o| buf.get(o..)?.strip_prefix(b"\n"))
        .and_then(|rest| rest.get(..rest.iter().position(|&b| b == b'\n')?))
        .and_then(PosixTz::parse);

    Some(Tz {
        transitions,
        types,
        ttinfos,
        footer,
    })
}

impl Tz {
    /// UT offset (seconds) effective at `t` (seconds since the epoch).
    pub fn utoff_at(&self, t: i64) -> i32 {
        self.info_at(t).0
    }

    /// `(UT offset seconds, is-DST)` effective at `t` — the DST bit
    /// picks between the standard / daylight display names in
    /// [`crate::tz::zone_long_name`].
    pub fn info_at(&self, t: i64) -> (i32, bool) {
        // after the last transition, or at every instant when there is
        // none: the footer rule (RFC 8536 §3.3)
        if let Some(rule) = &self.footer
            && self.transitions.last().is_none_or(|&last| t > last)
        {
            return rule.info_at(t);
        }
        // before the first transition (or no transitions at all): the
        // first non-DST type, else type 0 — RFC 8536 §3.2.
        if self.transitions.is_empty() || t < self.transitions[0] {
            return self
                .ttinfos
                .iter()
                .find(|i| !i.isdst)
                .or_else(|| self.ttinfos.first())
                .map(|i| (i.utoff, i.isdst))
                .unwrap_or((0, false));
        }
        // largest index whose transition instant is ≤ t.
        let idx = self.transitions.partition_point(|&x| x <= t) - 1;
        let ti = *self.types.get(idx).unwrap_or(&0) as usize;
        self.ttinfos
            .get(ti)
            .map(|i| (i.utoff, i.isdst))
            .unwrap_or((0, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal valid v2 TZif with a single fixed-offset ttinfo
    /// and zero transitions, so `utoff_at` must return `offset` always.
    fn make_min_tzif(offset: i32) -> Vec<u8> {
        fn header(out: &mut Vec<u8>) {
            out.extend_from_slice(b"TZif2"); // magic + version
            out.extend_from_slice(&[0u8; 15]); // reserved
            out.extend_from_slice(&0u32.to_be_bytes()); // isutcnt
            out.extend_from_slice(&0u32.to_be_bytes()); // isstdcnt
            out.extend_from_slice(&0u32.to_be_bytes()); // leapcnt
            out.extend_from_slice(&0u32.to_be_bytes()); // timecnt
            out.extend_from_slice(&1u32.to_be_bytes()); // typecnt = 1
            out.extend_from_slice(&1u32.to_be_bytes()); // charcnt = 1
        }
        let mut out = Vec::new();
        // v1 block: header + 1 ttinfo (6 B) + 1 designation byte.
        header(&mut out);
        out.extend_from_slice(&offset.to_be_bytes()); // utoff
        out.push(0); // isdst
        out.push(0); // desigidx
        out.push(0); // designation "\0"
        // v2 block: header + 1 ttinfo + 1 designation byte.
        header(&mut out);
        out.extend_from_slice(&offset.to_be_bytes());
        out.push(0);
        out.push(0);
        out.push(0);
        out
    }

    #[test]
    fn synthetic_fixed_offset_parses() {
        let buf = make_min_tzif(32400); // +09:00, JST-like
        let tz = parse_tzif(&buf).expect("parse min tzif");
        assert_eq!(tz.utoff_at(0), 32400);
        assert_eq!(tz.utoff_at(2_000_000_000), 32400);
        assert_eq!(tz.utoff_at(-2_000_000_000), 32400);
    }

    /// A v2 TZif with the given transitions `(instant, type)`, ttinfos
    /// `(utoff, isdst)`, `leaps` leap records and `footer` bytes after
    /// the v2 block; the indicator arrays are present so the footer
    /// offset counts every section.
    fn make_tzif(trans: &[(i64, u8)], types: &[(i32, bool)], leaps: u32, footer: &[u8]) -> Vec<u8> {
        let mut out = make_min_tzif(0);
        let v2 = out.len() - (HEADER_LEN + 6 + 1);
        out.truncate(v2);
        out.extend_from_slice(b"TZif2");
        out.extend_from_slice(&[0u8; 15]);
        let n = types.len() as u32;
        for c in [n, n, leaps, trans.len() as u32, n, 4] {
            out.extend_from_slice(&c.to_be_bytes());
        }
        for (t, _) in trans {
            out.extend_from_slice(&t.to_be_bytes());
        }
        out.extend(trans.iter().map(|(_, i)| i));
        for (utoff, dst) in types {
            out.extend_from_slice(&utoff.to_be_bytes());
            out.extend_from_slice(&[*dst as u8, 0]);
        }
        out.extend_from_slice(b"XXX\0");
        out.extend(core::iter::repeat_n(
            0u8,
            12 * leaps as usize + 2 * types.len(),
        ));
        out.extend_from_slice(footer);
        out
    }

    fn at(y: i32, m: u32, d: u32) -> i64 {
        crate::civil::days_from_civil(y, m, d) * 86400 + 12 * 3600
    }

    // New York's 2007 changes, then its rule as the footer
    const NY_TRANS: [(i64, u8); 2] = [(1_173_596_400, 1), (1_194_156_000, 0)];
    const NY_TYPES: [(i32, bool); 2] = [(-18000, false), (-14400, true)];

    #[test]
    fn footer_rule_after_last_transition() {
        let tz = make_tzif(&NY_TRANS, &NY_TYPES, 2, b"\nEST5EDT,M3.2.0,M11.1.0\n");
        let tz = parse_tzif(&tz).expect("parse");
        assert_eq!(tz.info_at(at(2007, 7, 1)), (-14400, true));
        assert_eq!(tz.info_at(at(2007, 12, 1)), (-18000, false));
        assert_eq!(tz.info_at(at(2040, 1, 15)), (-18000, false));
        assert_eq!(tz.info_at(at(2040, 7, 1)), (-14400, true));
        // 2040-03-11 is the second Sunday of March: 02:00 EST is 07:00Z
        let mar11 = crate::civil::days_from_civil(2040, 3, 11) * 86400 + 7 * 3600;
        assert_eq!(tz.utoff_at(mar11 - 1), -18000);
        assert_eq!(tz.utoff_at(mar11), -14400);
    }

    #[test]
    fn empty_or_bad_footer_keeps_last_type() {
        for footer in [
            &b"\n\n"[..],
            b"\nnot a rule\n",
            b"\nEST5EDT,M3.2.0,M11.1.0",
            b"",
        ] {
            let tz = parse_tzif(&make_tzif(&NY_TRANS, &NY_TYPES, 0, footer)).expect("parse");
            assert_eq!(tz.info_at(at(2040, 7, 1)), (-18000, false));
            assert_eq!(tz.info_at(at(2007, 7, 1)), (-14400, true));
        }
    }

    #[test]
    fn footer_without_transitions_covers_all_time() {
        let tz = parse_tzif(&make_tzif(&[], &[(0, false)], 0, b"\n<+03>-3\n")).expect("parse");
        assert_eq!(tz.utoff_at(at(1900, 1, 1)), 10800);
        assert_eq!(tz.utoff_at(at(2040, 7, 1)), 10800);
    }

    #[test]
    fn footer_version_3_extensions() {
        // negative change times, as in Nuuk's rule since 2023
        let nuuk = make_tzif(
            &[],
            &[(-7200, false)],
            0,
            b"\n<-02>2<-01>,M3.5.0/-1,M10.5.0/0\n",
        );
        let tz = parse_tzif(&nuuk).expect("parse");
        assert_eq!(tz.info_at(at(2040, 1, 15)), (-7200, false));
        assert_eq!(tz.info_at(at(2040, 7, 1)), (-3600, true));
        // 2040-03-25 is March's last Sunday: -01:00 local (-02) is 01:00Z
        let mar25 = crate::civil::days_from_civil(2040, 3, 25) * 86400 + 3600;
        assert_eq!(tz.utoff_at(mar25 - 1), -7200);
        assert_eq!(tz.utoff_at(mar25), -3600);
        // daylight all year: starts January 1 00:00, ends after December 31 24:00
        let all = make_tzif(&[], &[(-18000, false)], 0, b"\nEST5EDT,0/0,J365/25\n");
        let tz = parse_tzif(&all).expect("parse");
        for t in [at(2040, 1, 1) - 12 * 3600, at(2040, 7, 1), at(2040, 12, 31)] {
            assert_eq!(tz.info_at(t), (-14400, true));
        }
    }

    #[test]
    fn host_new_york_after_its_table() {
        // a host without the zone file has nothing to check
        let Some(buf) = crate::tz::read_file(b"/usr/share/zoneinfo/America/New_York\0") else {
            return;
        };
        let tz = parse_tzif(&buf).expect("parse America/New_York");
        assert_eq!(tz.utoff_at(at(2040, 7, 1)) / 60, -240);
        assert_eq!(tz.utoff_at(at(2040, 1, 15)) / 60, -300);
        assert_eq!(tz.utoff_at(at(2100, 7, 1)) / 60, -240);
    }

    #[test]
    fn rejects_non_tzif() {
        assert!(parse_tzif(b"not a tzif file at all").is_none());
        assert!(parse_tzif(b"TZif1\0\0\0").is_none()); // v1 unsupported
        assert!(parse_tzif(b"").is_none());
    }
}
