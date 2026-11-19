//! Levels 4 to 6: one search per match instead of lazy evaluation at
//! every position.
//!
//! Each step takes the match at the current position (found by the
//! previous step when it can be), then searches once at the position
//! just past it. When that next match extends backwards far enough to
//! cover the current one, the current one is dropped in its favour.
//! Positions are hashed on their first four bytes, so the chains hold
//! only candidates that already share four bytes and matches shorter
//! than four bytes are written as literals. A search quarters what is
//! left of its chain once it holds a match of `good` bytes.
//!
//! The match waiting for the next step lives in the state
//! (`match_available`, `match_length`, `match_start`, with `prev_match`
//! the first position not yet linked into the hash chains), so a step
//! can stop for input and resume with the output unchanged.

#![forbid(unsafe_code)]

use super::lz77::{common, tally_lit, tally_match, window_byte};
use super::{Deflate, HASH_SIZE, MAX_DIST, MAX_MATCH, MIN_LOOKAHEAD, WMASK, WSIZE, block};

// shorter matches are found only by hash collision
const MIN_LEN: usize = 4;
// a step waits for a full match of lookahead past its current match; the
// window slides that much earlier than for the other strategies so it
// never fills up while the step waits
const SLIDE_AT: usize = WSIZE + MAX_DIST - MAX_MATCH;
// a match extended backwards stops growing here, below the length limit
const FIZZLE_MAX: usize = 256;
// chain entries tested by their bytes alone before a search gives up
const PROBES: usize = 2;

#[inline(always)]
fn le32(b: &[u8], i: usize) -> u32 {
    match b.get(i..i + 4) {
        Some(&[a, c, d, e]) => u32::from_le_bytes([a, c, d, e]),
        _ => 0,
    }
}

/// The chain of the four bytes `v`.
#[inline(always)]
fn hash(v: u32) -> usize {
    (v.wrapping_mul(0x9e37_79b1) >> (32 - HASH_SIZE.trailing_zeros())) as usize & (HASH_SIZE - 1)
}

/// Links `pos` into its chain; returns the previous chain head (0 when
/// there is none). Four bytes from `pos` on must be filled.
#[inline(always)]
fn insert(st: &mut Deflate, pos: usize) -> usize {
    let h = hash(le32(&st.window, pos));
    let head = st.head[h];
    st.prev[pos & WMASK] = head;
    st.head[h] = pos as u16;
    usize::from(head)
}

/// A match (or a literal, `len` 1) starting at window position `start`,
/// copied from `src`.
#[derive(Clone, Copy)]
struct Match {
    start: usize,
    len: usize,
    src: u32,
}

/// Links `pos` into its chain and searches it, with `avail` filled bytes
/// from `pos` on. Matches shorter than `MIN_LEN` come back as a literal.
#[inline(always)]
fn find(st: &mut Deflate, pos: usize, avail: usize) -> Match {
    let lit = Match {
        start: pos,
        len: 1,
        src: 0,
    };
    if avail < MIN_LEN {
        return lit;
    }
    let head = insert(st, pos);
    let start4 = le32(&st.window, pos);
    // the first candidates are tested by their bytes before their
    // positions: on input without matches these tests fail every time and
    // predict well, where a test of the position would not
    let mut cur = head;
    let mut probes = PROBES;
    while le32(&st.window, cur) != start4 {
        probes -= 1;
        if probes == 0 {
            return lit;
        }
        cur = usize::from(st.prev[cur & WMASK]);
    }
    if !reachable(head, pos) || (cur != head && (cur >= head || !reachable(cur, pos))) {
        return lit;
    }
    match longest(st, pos, avail, cur) {
        Some((len, src)) => Match {
            start: pos,
            len,
            src: src as u32,
        },
        None => lit,
    }
}

#[inline(always)]
fn reachable(cand: usize, pos: usize) -> bool {
    cand != 0 && cand < pos && pos - cand <= MAX_DIST
}

/// Walks the chain from `cur` for the longest match at `pos` of at least
/// `MIN_LEN` bytes.
fn longest(st: &Deflate, pos: usize, avail: usize, mut cur: usize) -> Option<(usize, usize)> {
    let maxlen = MAX_MATCH.min(avail);
    let nice = (st.nice as usize).min(maxlen);
    let limit = pos.saturating_sub(MAX_DIST);
    let scan = st.window.get(pos..pos + maxlen)?;
    let start4 = le32(scan, 0);
    let mut best = MIN_LEN - 1;
    // the four bytes ending at the one a longer match must add
    let mut end4 = le32(scan, best - 3);
    let mut found = None;
    let mut chain = st.chain;
    let good = st.good as usize;
    loop {
        if let Some(cand) = st.window.get(cur..cur + maxlen)
            && le32(cand, best - 3) == end4
            && le32(cand, 0) == start4
        {
            let len = common(scan, cand);
            if len > best {
                found = Some((len, cur));
                if len >= nice {
                    break;
                }
                // a good match already in hand is rarely beaten far down
                // the chain
                if best < good && len >= good {
                    chain >>= 2;
                }
                best = len;
                end4 = le32(scan, best - 3);
            }
        }
        let next = usize::from(st.prev[cur & WMASK]);
        chain = chain.saturating_sub(1);
        if next <= limit || next >= cur || chain == 0 {
            break;
        }
        cur = next;
    }
    found
}

/// Links the positions inside `m` that are not linked yet: all of them
/// for a match up to `16 * lazy`, only the last for a longer one.
/// Positions below `linked` are already in the chains; `end` is the end
/// of the filled window.
fn insert_match(st: &mut Deflate, m: Match, linked: usize, end: usize) {
    if m.len < MIN_LEN {
        return;
    }
    let last = (m.start + m.len).min(end.saturating_sub(MIN_LEN - 1));
    let from = if m.len <= 16 * st.lazy as usize {
        m.start.max(linked) + 1
    } else {
        (m.start + m.len - 1).max(linked + 1)
    };
    let Deflate {
        window, head, prev, ..
    } = st;
    let Some(bytes) = window.get(from..last + MIN_LEN - 1) else {
        return;
    };
    for (pos, b) in (from..).zip(bytes.windows(MIN_LEN)) {
        let h = hash(le32(b, 0));
        prev[pos & WMASK] = head[h];
        head[h] = pos as u16;
    }
}

/// Moves `next` backwards over the end of `cur` while the bytes before
/// both of its ends agree; takes the move only if it leaves at most one
/// literal of `cur`.
fn fizzle(st: &Deflate, cur: &mut Match, next: &mut Match) {
    let c = cur.len;
    let ns = next.src as usize;
    if c <= 1 || c > ns + 1 || c > next.start + 1 {
        return;
    }
    if window_byte(st, ns + 1 - c) != window_byte(st, next.start + 1 - c) {
        return;
    }
    let limit = next.start.saturating_sub(MAX_DIST);
    let (mut cl, mut n) = (c, *next);
    let mut src = ns;
    while cl >= 1
        && n.start > limit
        && n.len < FIZZLE_MAX
        && src > 1
        && window_byte(st, src - 1) == window_byte(st, n.start - 1)
    {
        n.start -= 1;
        src -= 1;
        n.len += 1;
        cl -= 1;
    }
    if cl == c || cl > 1 {
        return;
    }
    n.src = src as u32;
    cur.len = cl;
    *next = n;
}

/// Tallies `m`: a match, one literal, or nothing (a match `fizzle`
/// absorbed completely). Returns whether the symbol buffer is full.
fn emit(st: &mut Deflate, m: Match) -> bool {
    match m.len {
        0 => false,
        1..MIN_LEN => tally_lit(st, window_byte(st, m.start)),
        len => {
            let dist = (m.start as u32).wrapping_sub(m.src) as usize;
            tally_match(st, dist, len)
        }
    }
}

/// Advances the encoder at levels 4 to 6. Returns `true` when it wrote a
/// block, `false` when it needs more input.
pub(super) fn medium(st: &mut Deflate) -> bool {
    let finishing = st.finishing != 0;
    let mut s = st.strstart as usize;
    let mut look = st.lookahead as usize;
    // the match waiting at `s`: length, source, first position not linked
    let mut pend = (st.match_available != 0).then_some((
        st.match_length as usize,
        st.match_start,
        st.prev_match as usize,
    ));
    let wrote = loop {
        if s >= SLIDE_AT {
            save(st, s, look, pend);
            st.slide();
            s = st.strstart as usize;
            pend = pend.map(|_| {
                (
                    st.match_length as usize,
                    st.match_start,
                    st.prev_match as usize,
                )
            });
        }
        if look < MIN_LOOKAHEAD && !finishing {
            break None;
        }
        if look == 0 {
            break Some(true);
        }
        let (len, src, linked) = match pend {
            Some(p) => p,
            None => {
                let m = find(st, s, look);
                (m.len, m.src, s)
            }
        };
        pend = Some((len, src, linked));
        if !finishing && look < len + MIN_LOOKAHEAD {
            break None;
        }
        let mut cur = Match { start: s, len, src };
        insert_match(st, cur, linked, s + look);
        let q = s + len;
        pend = None;
        if look > len {
            let mut next = find(st, q, look - len);
            if next.len >= MIN_LEN {
                fizzle(st, &mut cur, &mut next);
            }
            pend = Some((next.len, next.src, q));
        }
        let full = emit(st, cur);
        s += cur.len;
        look -= cur.len;
        if full {
            break Some(false);
        }
    };
    save(st, s, look, pend);
    match wrote {
        Some(last) => {
            block::flush(st, last);
            true
        }
        None => false,
    }
}

/// Stores the walk's position and waiting match back into the state.
fn save(st: &mut Deflate, s: usize, look: usize, pend: Option<(usize, u32, usize)>) {
    st.strstart = s as u32;
    st.lookahead = look as u32;
    st.match_available = u32::from(pend.is_some());
    if let Some((len, src, linked)) = pend {
        st.match_length = len as u32;
        st.match_start = src;
        st.prev_match = linked as u32;
    }
}
