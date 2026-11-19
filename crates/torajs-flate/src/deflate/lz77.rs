//! Match finding: hash chains over the window, and the three ways of
//! walking the input (stored, greedy, lazy) that zlib's levels select;
//! levels 4 to 6 walk it in `medium`.
//!
//! Every function here returns at a point where the encoder can stop
//! and resume on the next call: either a block was written to pending
//! output, or the lookahead ran short and more input is needed.

#![forbid(unsafe_code)]

use super::{
    Deflate, FAST, HASH_SIZE, MAX_DIST, MAX_MATCH, MEDIUM, MIN_LOOKAHEAD, MIN_MATCH, STORED, SYMS,
    WMASK, WSIZE, block,
};

// a 3-byte match farther back than this costs more than its literals
const TOO_FAR: usize = 4096;

/// Advances the encoder. Returns `true` when it wrote a block (output
/// may be pending), `false` when it needs more input.
pub(super) fn compress(st: &mut Deflate) -> bool {
    match st.strategy {
        STORED => stored(st),
        FAST => fast(st),
        MEDIUM => super::medium::medium(st),
        _ => slow(st),
    }
}

#[inline(always)]
fn hash(w: &[u8; 2 * WSIZE], pos: usize) -> usize {
    let m = 2 * WSIZE - 1;
    let v = u32::from(w[pos & m])
        | u32::from(w[(pos + 1) & m]) << 8
        | u32::from(w[(pos + 2) & m]) << 16;
    (v.wrapping_mul(0x9e37_79b1) >> (32 - HASH_SIZE.trailing_zeros())) as usize & (HASH_SIZE - 1)
}

/// Links `pos` into its hash chain; returns the previous chain head
/// (0 when there is none). `pos + 2` must be inside the lookahead.
#[inline(always)]
fn insert(st: &mut Deflate, pos: usize) -> usize {
    let h = hash(&st.window, pos);
    let head = st.head[h];
    st.prev[pos & WMASK] = head;
    st.head[h] = pos as u16;
    usize::from(head)
}

/// The length of the common prefix of `a` and `b`.
#[inline(always)]
pub(super) fn common(a: &[u8], b: &[u8]) -> usize {
    let (ca, ra) = a.as_chunks::<8>();
    let (cb, _) = b.as_chunks::<8>();
    let mut n = 0;
    for (x, y) in ca.iter().zip(cb) {
        let d = u64::from_le_bytes(*x) ^ u64::from_le_bytes(*y);
        if d != 0 {
            return n + (d.trailing_zeros() / 8) as usize;
        }
        n += 8;
    }
    let tail = b.get(n..).unwrap_or_default();
    n + ra.iter().zip(tail).take_while(|(x, y)| x == y).count()
}

/// Walks the hash chain from `cur` for the longest match at `strstart`
/// that beats `prev_length`. Sets `match_start` when it finds one;
/// returns the best length (`prev_length` when nothing beat it).
fn longest_match(st: &mut Deflate, mut cur: usize) -> usize {
    let strstart = st.strstart as usize;
    let lookahead = st.lookahead as usize;
    let mut chain = st.chain;
    if st.prev_length >= st.good {
        chain >>= 2;
    }
    let nice = (st.nice as usize).min(lookahead);
    let maxlen = MAX_MATCH.min(lookahead);
    let limit = strstart.saturating_sub(MAX_DIST);
    let mut best = st.prev_length as usize;
    let Some(scan) = st.window.get(strstart..strstart + maxlen) else {
        return best;
    };
    if best >= maxlen {
        return best;
    }
    loop {
        if let Some(cand) = st.window.get(cur..cur + maxlen)
            && cand.get(best) == scan.get(best)
            && cand.first() == scan.first()
        {
            let len = common(scan, cand);
            if len > best {
                st.match_start = cur as u32;
                best = len;
                if len >= nice {
                    break;
                }
            }
        }
        let next = usize::from(st.prev[cur & WMASK]);
        chain = chain.saturating_sub(1);
        if next <= limit || next >= cur || chain == 0 {
            break;
        }
        cur = next;
    }
    best
}

/// Whether a chain head found at `strstart` may be followed.
#[inline(always)]
fn reachable(st: &Deflate, head: usize) -> bool {
    let s = st.strstart as usize;
    head != 0 && head < s && s - head <= MAX_DIST
}

pub(super) fn tally_lit(st: &mut Deflate, lit: u8) -> bool {
    let i = st.sym_count as usize % SYMS;
    st.sym_dist[i] = 0;
    st.sym_lc[i] = lit;
    st.sym_count = i as u32 + 1;
    st.sym_count as usize == SYMS
}

pub(super) fn tally_match(st: &mut Deflate, dist: usize, len: usize) -> bool {
    let i = st.sym_count as usize % SYMS;
    st.sym_dist[i] = dist as u16;
    st.sym_lc[i] = (len - MIN_MATCH) as u8;
    st.sym_count = i as u32 + 1;
    st.sym_count as usize == SYMS
}

/// Slides the window as soon as the match position reaches the point
/// where a full match could run off its end. Sliding here, at a fixed
/// position, rather than when input arrives keeps the output independent
/// of how the input was split.
#[inline(always)]
fn slide_if_due(st: &mut Deflate) {
    if st.strstart as usize >= WSIZE + MAX_DIST {
        st.slide();
    }
}

/// Whether to stop for input: the lookahead is short and the stream is
/// not being finished.
#[inline(always)]
fn starved(st: &mut Deflate) -> bool {
    slide_if_due(st);
    (st.lookahead as usize) < MIN_LOOKAHEAD && st.finishing == 0
}

pub(super) fn window_byte(st: &Deflate, pos: usize) -> u8 {
    st.window[pos & (2 * WSIZE - 1)]
}

/// Level 0: stored blocks of at most `MAX_DIST` bytes, so a block's
/// bytes are still in the window when it is written.
fn stored(st: &mut Deflate) -> bool {
    loop {
        slide_if_due(st);
        let run = (st.strstart as i64 - i64::from(st.block_start)).max(0) as usize;
        if run >= MAX_DIST {
            block::flush(st, false);
            return true;
        }
        if st.lookahead == 0 {
            if st.finishing != 0 {
                block::flush(st, true);
                return true;
            }
            return false;
        }
        let n = (st.lookahead as usize).min(MAX_DIST - run);
        st.strstart += n as u32;
        st.lookahead -= n as u32;
    }
}

/// Levels 1 to 3: take the longest match at each position at once;
/// matches no longer than `lazy` have their positions hashed.
fn fast(st: &mut Deflate) -> bool {
    loop {
        if starved(st) {
            return false;
        }
        if st.lookahead == 0 {
            block::flush(st, true);
            return true;
        }
        let mut head = 0;
        if st.lookahead as usize >= MIN_MATCH {
            head = insert(st, st.strstart as usize);
        }
        let mut len = 0;
        if reachable(st, head) {
            len = longest_match(st, head);
        }
        let full = if len >= MIN_MATCH {
            let dist = st.strstart.wrapping_sub(st.match_start) as usize;
            let full = tally_match(st, dist, len);
            st.lookahead -= len as u32;
            if len <= st.lazy as usize && st.lookahead as usize >= MIN_MATCH {
                for _ in 1..len {
                    st.strstart += 1;
                    insert(st, st.strstart as usize);
                }
                st.strstart += 1;
            } else {
                st.strstart += len as u32;
            }
            full
        } else {
            let lit = window_byte(st, st.strstart as usize);
            st.lookahead -= 1;
            st.strstart += 1;
            tally_lit(st, lit)
        };
        if full {
            block::flush(st, false);
            return true;
        }
    }
}

/// Levels 7 to 9: a match is only taken if the match at the next
/// position is not longer; searching stops early once a match reaches
/// `lazy`.
fn slow(st: &mut Deflate) -> bool {
    loop {
        if starved(st) {
            return false;
        }
        if st.lookahead == 0 {
            if st.match_available != 0 {
                let lit = window_byte(st, (st.strstart as usize).wrapping_sub(1));
                tally_lit(st, lit);
                st.match_available = 0;
            }
            block::flush(st, true);
            return true;
        }
        let mut head = 0;
        if st.lookahead as usize >= MIN_MATCH {
            head = insert(st, st.strstart as usize);
        }
        st.prev_length = st.match_length;
        st.prev_match = st.match_start;
        st.match_length = (MIN_MATCH - 1) as u32;
        if reachable(st, head) && st.prev_length < st.lazy {
            let len = longest_match(st, head);
            let far = (st.strstart.wrapping_sub(st.match_start) as usize) > TOO_FAR;
            st.match_length = if len == MIN_MATCH && far {
                (MIN_MATCH - 1) as u32
            } else {
                len as u32
            };
        }
        let prev = st.prev_length as usize;
        if prev >= MIN_MATCH && st.match_length as usize <= prev {
            let max_insert =
                (st.strstart as usize + st.lookahead as usize).saturating_sub(MIN_MATCH);
            let dist = st.strstart.wrapping_sub(1).wrapping_sub(st.prev_match) as usize;
            let full = tally_match(st, dist, prev);
            st.lookahead -= (prev - 1) as u32;
            for _ in 0..prev - 2 {
                st.strstart += 1;
                if st.strstart as usize <= max_insert {
                    insert(st, st.strstart as usize);
                }
            }
            st.match_available = 0;
            st.match_length = (MIN_MATCH - 1) as u32;
            st.strstart += 1;
            if full {
                block::flush(st, false);
                return true;
            }
        } else if st.match_available != 0 {
            let lit = window_byte(st, (st.strstart as usize).wrapping_sub(1));
            let full = tally_lit(st, lit);
            if full {
                block::flush(st, false);
            }
            st.strstart += 1;
            st.lookahead -= 1;
            if full {
                return true;
            }
        } else {
            st.match_available = 1;
            st.strstart += 1;
            st.lookahead -= 1;
        }
    }
}
