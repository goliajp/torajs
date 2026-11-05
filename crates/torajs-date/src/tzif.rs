//! In-house IANA TZif (RFC 8536) v2 reader.
//!
//! Only the subset RFC 8536 calls the "version-2+ data block" is
//! parsed: 8-byte transition times, their type indices, and the
//! `ttinfo` UT-offset table. Leap seconds, designation strings, and the
//! trailing POSIX TZ rule are irrelevant to offset lookup and skipped.

/// One `ttinfo` record: a UT offset plus its DST flag.
struct TtInfo {
    utoff: i32,
    isdst: bool,
}

/// Parsed timezone: sorted transition instants, the type index each
/// transition switches to, and the offset table they index.
pub struct Tz {
    transitions: Vec<i64>,
    types: Vec<u8>,
    ttinfos: Vec<TtInfo>,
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

    Some(Tz {
        transitions,
        types,
        ttinfos,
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

    #[test]
    fn rejects_non_tzif() {
        assert!(parse_tzif(b"not a tzif file at all").is_none());
        assert!(parse_tzif(b"TZif1\0\0\0").is_none()); // v1 unsupported
        assert!(parse_tzif(b"").is_none());
    }
}
