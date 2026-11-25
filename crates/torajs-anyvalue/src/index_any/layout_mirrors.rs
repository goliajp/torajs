// Layout mirrors for the length fast paths (kept inline per the
// one-constant-per-crate convention, same as torajs-arr's ANY_HEAP):
// torajs-arr `ARR_LEN_OFF` / torajs-str `STR_LEN_OFF` (u32 code
// units) / torajs-str `SUBSTR_LEN_OFF` (u64 code units) /
// `FLAG_SUBSTR_INLINE` (HeapHeader flags bit 0).
pub(crate) const MIRROR_ARR_LEN_OFF: usize = torajs_abi::arr::ARR_LEN_OFF;
// Accessor-entry sentinel in the dynobj probe's tag channel — mirror
// of torajs-core `ssa_lower_accessor.rs::ANY_ACCESSOR_TAG`.
pub(crate) const INDEX_ANY_ACCESSOR_TAG: u64 = torajs_abi::ANY_ACCESSOR_TAG;
pub(crate) const MIRROR_STR_LEN_OFF: usize = torajs_abi::str::STR_LEN_OFF;
pub(crate) const MIRROR_SUBSTR_LEN_OFF: usize = torajs_abi::str::SUBSTR_LEN_OFF;
pub(crate) const MIRROR_FLAG_SUBSTR_INLINE: u16 = torajs_abi::str::FLAG_SUBSTR_INLINE;

/// Count UTF-16 code units of a UTF-8 byte payload (≤ 5 bytes for a
/// ShortStr, so a simple lead-byte walk suffices; 4-byte sequences
/// decode to astral cps = 2 units).
pub(crate) fn utf16_units_of_utf8(payload: &[u8]) -> i64 {
    let mut units = 0i64;
    let mut i = 0usize;
    while i < payload.len() {
        let b = payload[i];
        let (adv, u) = if b < 0x80 {
            (1, 1)
        } else if b < 0xE0 {
            (2, 1)
        } else if b < 0xF0 {
            (3, 1)
        } else {
            (4, 2)
        };
        i += adv;
        units += u;
    }
    units
}
