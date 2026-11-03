// a seeded generator and byte mutators for the fuzz driver; a test crate
// takes it with `#[path = "common/mutate.rs"] mod mutate;`
#![allow(dead_code)]

/// SplitMix64: small, fast, and the same sequence on every platform.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A value in `0..n`; 0 when `n` is 0.
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_u64() % n as u64) as usize
    }

    /// A value in `lo..=hi`.
    pub fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.below(hi - lo + 1)
    }

    /// True `num` times in `den`.
    pub fn chance(&mut self, num: usize, den: usize) -> bool {
        self.below(den) < num
    }

    pub fn byte(&mut self) -> u8 {
        self.next_u64() as u8
    }

    pub fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.byte()).collect()
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

const INTERESTING_BYTES: [u8; 8] = [0x00, 0x01, 0x03, 0x04, 0x7f, 0x80, 0xfe, 0xff];

/// Applies one to `max` random mutations to `data`; `donors` supply
/// spliced-in bytes.
pub fn mutate(rng: &mut Rng, data: &mut Vec<u8>, donors: &[&[u8]], max: usize) {
    for _ in 0..rng.range(1, max) {
        mutate_once(rng, data, donors);
    }
}

fn mutate_once(rng: &mut Rng, data: &mut Vec<u8>, donors: &[&[u8]]) {
    let len = data.len();
    match rng.below(9) {
        // flip one bit
        0 if len > 0 => {
            let i = rng.below(len);
            data[i] ^= 1 << rng.below(8);
        }
        // overwrite one byte
        1 if len > 0 => {
            let i = rng.below(len);
            data[i] = if rng.chance(1, 2) {
                *rng.pick(&INTERESTING_BYTES)
            } else {
                rng.byte()
            };
        }
        // truncate
        2 if len > 0 => data.truncate(rng.below(len)),
        // insert random bytes
        3 => {
            let at = rng.below(len + 1);
            let n = rng.range(1, 16);
            let extra = rng.bytes(n);
            data.splice(at..at, extra);
        }
        // delete a range
        4 if len > 0 => {
            let at = rng.below(len);
            let n = rng.range(1, (len - at).min(64));
            data.drain(at..at + n);
        }
        // duplicate a range somewhere else
        5 if len > 0 => {
            let at = rng.below(len);
            let n = rng.range(1, (len - at).min(256));
            let copy = data[at..at + n].to_vec();
            let to = rng.below(len + 1);
            data.splice(to..to, copy);
        }
        // rewrite what may be a length field
        6 if len > 0 => rewrite_length(rng, data),
        // splice in a piece of a donor
        7 if !donors.is_empty() => {
            let donor = *rng.pick(donors);
            if donor.is_empty() {
                return;
            }
            let from = rng.below(donor.len());
            let n = rng.range(1, (donor.len() - from).min(512));
            let at = rng.below(len + 1);
            let cut = rng.below(len - at + 1).min(n);
            data.splice(at..at + cut, donor[from..from + n].iter().copied());
        }
        // swap two bytes
        8 if len > 1 => {
            let (i, j) = (rng.below(len), rng.below(len));
            data.swap(i, j);
        }
        _ => {}
    }
}

/// Writes a 1-, 2- or 3-byte big-endian value at a random offset: a
/// boundary value relative to what follows, or a random one.
fn rewrite_length(rng: &mut Rng, data: &mut [u8]) {
    let width = rng.range(1, 3);
    if data.len() < width {
        return;
    }
    let at = rng.below(data.len() - width + 1);
    let rest = (data.len() - at - width) as u64;
    let candidates = [
        0,
        1,
        rest.saturating_sub(1),
        rest,
        rest + 1,
        rest + 255,
        0x4000,
        0x4001,
        0x4100,
        0x4101,
        u64::MAX,
        rng.next_u64(),
    ];
    let value = *rng.pick(&candidates);
    let be = value.to_be_bytes();
    data[at..at + width].copy_from_slice(&be[8 - width..]);
}

/// Splits `data` at random points into pieces of at least one byte.
pub fn chunks(rng: &mut Rng, len: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut left = len;
    while left > 0 {
        let n = match rng.below(4) {
            0 => 1,
            1 => rng.range(1, 8),
            2 => rng.range(1, 600),
            _ => left,
        }
        .min(left);
        out.push(n);
        left -= n;
    }
    out
}
