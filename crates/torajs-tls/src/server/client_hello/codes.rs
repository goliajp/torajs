//! Sets of two-byte code points (extension types, groups) on a small,
//! fixed stack: repeats and membership are found without storage, in
//! linear time, one window of the code space at a time.

/// Bits of a code point that pick its window.
const WINDOW_SHIFT: u32 = 12;

/// The window of `code`, one of 16: its top four bits.
pub(super) const fn window(code: u16) -> u16 {
    code >> WINDOW_SHIFT
}

/// The windows the code points of `codes` fall in, one bit each.
pub(super) fn windows(codes: impl Iterator<Item = u16>) -> impl Iterator<Item = u16> {
    let used = codes.fold(0u16, |used, code| used | 1 << window(code));
    (0..16).filter(move |w| used & 1 << w != 0)
}

/// The code points of one window seen so far: one bit each for the
/// 4096 code points of the window, 512 bytes.
pub(super) struct Window([u64; 64]);

impl Window {
    pub(super) const fn new() -> Self {
        Window([0; 64])
    }

    const fn slot(code: u16) -> (usize, u64) {
        let low = code & ((1 << WINDOW_SHIFT) - 1);
        ((low / 64) as usize, 1 << (low % 64))
    }

    /// Adds `code`, which must lie in this window; `false` when it was in
    /// already.
    pub(super) fn insert(&mut self, code: u16) -> bool {
        let (word, bit) = Window::slot(code);
        let fresh = self.0[word] & bit == 0;
        self.0[word] |= bit;
        fresh
    }

    pub(super) fn contains(&self, code: u16) -> bool {
        let (word, bit) = Window::slot(code);
        self.0[word] & bit != 0
    }
}

/// The first of `codes` that repeats an earlier one, by the position
/// paired with it. `codes` is walked once per window it touches, so it
/// must give the same items every time.
pub(super) fn first_repeat<I>(codes: impl Fn() -> I) -> Option<usize>
where
    I: Iterator<Item = (usize, u16)>,
{
    let mut first: Option<usize> = None;
    for w in windows(codes().map(|(_, code)| code)) {
        let mut seen = Window::new();
        let repeat = codes()
            .filter(|&(_, code)| window(code) == w)
            .find(|&(_, code)| !seen.insert(code));
        if let Some((at, _)) = repeat {
            first = Some(first.map_or(at, |f| f.min(at)));
        }
    }
    first
}

#[cfg(test)]
mod tests {
    use super::{Window, first_repeat, window, windows};

    fn positions(codes: &[u16]) -> impl Iterator<Item = (usize, u16)> + '_ {
        codes.iter().copied().enumerate()
    }

    #[test]
    fn repeats_are_found_in_every_window_and_the_earliest_wins() {
        assert_eq!(first_repeat(|| positions(&[])), None);
        assert_eq!(first_repeat(|| positions(&[0, 1, 0x1000, 0xffff])), None);
        // equal low bits in different windows are different code points
        assert_eq!(first_repeat(|| positions(&[0x0a0a, 0x1a0a, 0xfa0a])), None);
        assert_eq!(first_repeat(|| positions(&[0xfafa, 7, 0xfafa])), Some(2));
        assert_eq!(
            first_repeat(|| positions(&[0xfafa, 7, 9, 7, 0xfafa])),
            Some(3)
        );
        assert_eq!(first_repeat(|| positions(&[3, 3, 0xffff, 0xffff])), Some(1));
    }

    #[test]
    fn windows_lists_each_window_used_once() {
        let mut used = windows([0, 5, 0x1000, 0xfafa, 0xf000].into_iter());
        assert_eq!(
            (used.next(), used.next(), used.next(), used.next()),
            (Some(0), Some(1), Some(15), None)
        );
        assert_eq!(window(0x0fff), 0);
        let mut w = Window::new();
        assert!(w.insert(0x2fff) && !w.contains(0x2ffe) && w.contains(0x2fff));
        assert!(!w.insert(0x2fff));
    }
}
