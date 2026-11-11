//! The multi-byte indexes (§5) the CJK decoders read, one module per
//! index file, each its own statics.
//!
//! A stored entry is the low 16 bits of its code point, 0 where the
//! index has no entry: every index but Big5 stays in the BMP, and
//! Big5's entries past it are all in plane 2, which a bitmap marks.

pub(crate) mod big5;
pub(crate) mod euc_kr;
pub(crate) mod gb18030;
pub(crate) mod jis0208;
pub(crate) mod jis0212;

/// The index code point (§5) of `pointer` in a BMP index stored from
/// pointer `first` on.
pub(crate) fn bmp(code_points: &[u16], first: usize, pointer: usize) -> Option<char> {
    match *code_points.get(pointer.checked_sub(first)?)? {
        0 => None,
        unit => char::from_u32(u32::from(unit)),
    }
}

/// The index code point of `pointer` in index Big5.
pub(crate) fn big5(pointer: usize) -> Option<char> {
    let p = pointer.checked_sub(big5::FIRST)?;
    let unit = u32::from(*big5::CODE_POINTS.get(p)?);
    let plane_2 = (big5::PLANE_2[p / 32] >> (p % 32)) & 1;
    match (unit, plane_2) {
        (0, 0) => None,
        _ => char::from_u32((plane_2 << 17) | unit),
    }
}

/// The index code point of `pointer` in index jis0208.
pub(crate) fn jis0208(pointer: usize) -> Option<char> {
    bmp(&jis0208::CODE_POINTS, jis0208::FIRST, pointer)
}

/// The index gb18030 ranges code point (§5) of `pointer`.
pub(crate) fn gb18030_ranges(pointer: u32) -> Option<char> {
    if (pointer > 39419 && pointer < 189000) || pointer > 1237575 {
        return None;
    }
    if pointer == 7457 {
        return Some('\u{E7C7}');
    }
    // the first range starts at pointer 0
    let i = gb18030::RANGES.partition_point(|&(p, _)| p <= pointer) - 1;
    let (offset, code_point) = gb18030::RANGES[i];
    char::from_u32(code_point + pointer - offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookups_read_the_standards_entries() {
        // the first and last entries of each index file
        assert_eq!(big5(941), None);
        assert_eq!(big5(942), Some('\u{43F0}'));
        assert_eq!(big5(19781), Some('\u{79D4}'));
        assert_eq!(big5(19782), None);
        // the pointers Big5's decoder maps to two code points
        assert_eq!(big5(1133), None);
        assert_eq!(jis0208(0), Some('\u{3000}'));
        assert_eq!(jis0208(11103), Some('\u{9ED1}'));
        assert_eq!(jis0208(11104), None);
        let jis0212 = |p| bmp(&jis0212::CODE_POINTS, jis0212::FIRST, p);
        assert_eq!(jis0212(107), None);
        assert_eq!(jis0212(108), Some('\u{2D8}'));
        let gb = |p| bmp(&gb18030::CODE_POINTS, gb18030::FIRST, p);
        assert_eq!(gb(0), Some('\u{4E02}'));
        assert_eq!(gb(23939), Some('\u{E4C5}'));
        let kr = |p| bmp(&euc_kr::CODE_POINTS, euc_kr::FIRST, p);
        assert_eq!(kr(0), Some('\u{AC02}'));
    }

    #[test]
    fn big5_reaches_plane_2() {
        let plane_2 = (942..=19781).filter_map(big5).filter(|&c| c > '\u{FFFF}');
        assert_eq!(plane_2.count(), 1713);
    }

    #[test]
    fn ranges_reach_every_pointer_they_cover() {
        assert_eq!(gb18030_ranges(0), Some('\u{80}'));
        assert_eq!(gb18030_ranges(36), Some('\u{A5}'));
        assert_eq!(gb18030_ranges(7457), Some('\u{E7C7}'));
        assert_eq!(gb18030_ranges(39419), Some('\u{FFFF}'));
        assert_eq!(gb18030_ranges(39420), None);
        assert_eq!(gb18030_ranges(188999), None);
        assert_eq!(gb18030_ranges(189000), Some('\u{10000}'));
        assert_eq!(gb18030_ranges(1237575), Some('\u{10FFFF}'));
        assert_eq!(gb18030_ranges(1237576), None);
        // no pointer below 39420 lands on a surrogate
        assert!((0..=39419).all(|p| gb18030_ranges(p).is_some()));
    }
}
