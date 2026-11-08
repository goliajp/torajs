//! A class over 16-bit units or code points with many ranges (a
//! property such as `\p{L}`: hundreds) tested by a two-level table in
//! read-only data instead of a tree of compares.
//!
//! The table is one blob: a page index of little-endian `u16`, one
//! entry per 256-unit page up to the class's last page, each the byte
//! offset in the blob of that page's 256-bit map; the maps follow,
//! one per distinct page, so the empty and the full page are stored
//! once however many pages share them. A unit past the last page is
//! outside the class. The blob is interned like the byte maps, so the
//! walk's states and probes that test one class share it.
//!
//! When to map: a balanced tree over `k` ranges cuts the units into
//! about `2k + 1` intervals and costs one compare and one branch per
//! level, `log2(2k + 1)` levels, each branch data-dependent; the table
//! costs a fixed dozen instructions (two dependent loads, a guard
//! branch that only fails past the class's last page, one branch on
//! the bit). At [`WIDE_MAP_MIN_RANGES`] ranges the tree is five levels
//! deep, which is where the table is the shorter path; below it the
//! compares stay and the class takes no read-only data.

use crate::ssa::{BinOp, BlockId, IPred, InstKind, Operand, ValueId};

use super::Emit;

/// Fewest ranges a wide class reads from a table.
pub(super) const WIDE_MAP_MIN_RANGES: usize = 8;

/// Bytes of one page's map.
const PAGE_BYTES: usize = 32;

/// Pages the index of `ranges` covers: through the last unit of the
/// class.
fn index_pages(ranges: &[(u32, u32)]) -> usize {
    let last = ranges.iter().map(|&(_, hi)| hi).max().unwrap_or(0);
    (last >> 8) as usize + 1
}

/// Whether a wide class of `ranges` reads from a table: enough
/// ranges, and a blob whose every offset fits the index's `u16`. A
/// page that holds no range bound is empty or full, so the distinct
/// maps are at most two more than the pages that hold a bound.
pub(super) fn takes(ranges: &[(u32, u32)]) -> bool {
    let bound_pages = 2 * ranges.len();
    ranges.len() >= WIDE_MAP_MIN_RANGES
        && 2 * index_pages(ranges) + PAGE_BYTES * (bound_pages + 2) <= 0x1_0000
}

/// The blob of `ranges` (see the module doc) and its index length in
/// pages.
pub(super) fn blob(ranges: &[(u32, u32)]) -> (Vec<u8>, usize) {
    let pages = index_pages(ranges);
    let mut maps = vec![0u8; pages * PAGE_BYTES];
    for &(lo, hi) in ranges {
        for u in lo..=hi {
            maps[(u >> 3) as usize] |= 1 << (u & 7);
        }
    }
    let mut out = vec![0u8; 2 * pages];
    let mut seen: Vec<(&[u8], u16)> = Vec::new();
    for (p, map) in maps.chunks(PAGE_BYTES).enumerate() {
        let off = match seen.iter().find(|&&(m, _)| m == map) {
            Some(&(_, off)) => off,
            None => {
                let off = u16::try_from(out.len()).expect("blob offset past u16, see takes");
                out.extend_from_slice(map);
                seen.push((map, off));
                off
            }
        };
        out[2 * p..2 * p + 2].copy_from_slice(&off.to_le_bytes());
    }
    (out, pages)
}

/// Whether `u` lies in `ranges`, read from the blob: the answer `blob`
/// encodes for every unit up to `unit_max`.
#[cfg(test)]
fn lookup(blob: &[u8], pages: usize, u: u32) -> bool {
    let page = (u >> 8) as usize;
    if page >= pages {
        return false;
    }
    let off = u16::from_le_bytes([blob[2 * page], blob[2 * page + 1]]) as usize;
    blob[off + ((u >> 3) & 31) as usize] >> (u & 7) & 1 != 0
}

impl Emit<'_> {
    /// From `blk`, branch to `yes` when `u` lies in `ranges` (a class
    /// [`takes`] maps), else to `no`.
    pub(super) fn wide_map_test(
        &mut self,
        blk: BlockId,
        u: ValueId,
        ranges: &[(u32, u32)],
        yes: BlockId,
        no: BlockId,
    ) {
        let (bits, pages) = blob(ranges);
        let base = self.rodata(bits);
        let page = self.binop(blk, BinOp::LShr, u, Operand::ConstI64(8));
        let look = if pages as u32 > self.ir.unit_max() >> 8 {
            blk
        } else {
            let look = self.f.add_block();
            let inside = self.icmp(blk, IPred::Ult, page, Operand::ConstI64(pages as i64));
            self.cond_br(blk, inside, look, no);
            look
        };
        let off = self.f.append_inst(
            look,
            InstKind::LoadU16Dyn(Operand::Value(base), Operand::Value(page)),
            crate::ssa::Type::I64,
            None,
        );
        let eighth = self.binop(look, BinOp::LShr, u, Operand::ConstI64(3));
        let within = self.binop(look, BinOp::And, eighth, Operand::ConstI64(31));
        let at = self.binop(look, BinOp::Add, off, Operand::Value(within));
        let byte = self.f.append_inst(
            look,
            InstKind::LoadU8Dyn(Operand::Value(base), Operand::Value(at)),
            crate::ssa::Type::I64,
            None,
        );
        let shift = self.binop(look, BinOp::And, u, Operand::ConstI64(7));
        let moved = self.binop(look, BinOp::LShr, byte, Operand::Value(shift));
        let bit = self.binop(look, BinOp::And, moved, Operand::ConstI64(1));
        let hit = self.icmp(look, IPred::Ne, bit, Operand::ConstI64(0));
        self.cond_br(look, hit, yes, no);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssa_lower_regex_bake::matcher::matcher_ir;
    use torajs_regex::onepass::MatcherIr;

    fn in_ranges(ranges: &[(u32, u32)], u: u32) -> bool {
        ranges.iter().any(|&(lo, hi)| lo <= u && u <= hi)
    }

    /// Every class of every state with at least the mapped number of ranges.
    fn mapped_classes(ir: &MatcherIr) -> Vec<Vec<(u32, u32)>> {
        let mut out: Vec<Vec<(u32, u32)>> = Vec::new();
        for v in ir.states.iter().flat_map(|s| s.variants.iter()) {
            for e in &v.edges {
                let ranges: Vec<(u32, u32)> = v
                    .edges
                    .iter()
                    .filter(|o| o.target == e.target && o.saves == e.saves && o.clears == e.clears)
                    .map(|o| (o.lo, o.hi))
                    .collect();
                if takes(&ranges) && !out.contains(&ranges) {
                    out.push(ranges);
                }
            }
        }
        out
    }

    #[test]
    fn the_table_answers_every_unit_as_the_ranges_do() {
        for (pat, flags) in [
            (r"\p{L}+", "u"),
            (r"[^\p{L}]+", "u"),
            (r"(\p{Lu})(\p{Ll}+)", "u"),
            (r"\p{Script=Greek}+", "u"),
            (r"[aceĀ̀-́一가＀-０]+", ""),
        ] {
            let ir = matcher_ir(pat, flags, true).unwrap();
            let classes = mapped_classes(&ir);
            assert!(!classes.is_empty(), "{pat}");
            for ranges in classes {
                let (bits, pages) = blob(&ranges);
                for u in 0..=ir.unit_max() {
                    assert_eq!(
                        lookup(&bits, pages, u),
                        in_ranges(&ranges, u),
                        "{pat} {u:#x}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_letter_class_indexes_its_pages_and_shares_its_maps() {
        let ir = matcher_ir(r"\p{L}+", "u", true).unwrap();
        let classes = mapped_classes(&ir);
        assert_eq!(classes.len(), 1);
        let (bits, pages) = blob(&classes[0]);
        // GC=L (UCD 17.0) ends at U+33479
        assert_eq!(pages, 0x335);
        let maps = (bits.len() - 2 * pages) / PAGE_BYTES;
        assert!(maps < pages / 2, "{maps} maps for {pages} pages");
        // the walk reads one blob for both its states
        let mut strings = Vec::new();
        super::super::walk("m", &ir, &mut strings);
        assert_eq!(strings.len(), 1);
        assert_eq!(strings[0].bytes, bits);
    }

    #[test]
    fn few_ranges_keep_their_compares() {
        assert!(!takes(&[
            (0x30, 0x39),
            (0x41, 0x5A),
            (0x5F, 0x5F),
            (0x61, 0x7A)
        ]));
        let many: Vec<(u32, u32)> = (0..8).map(|k| (0x100 * k, 0x100 * k + 1)).collect();
        assert!(takes(&many));
    }
}
