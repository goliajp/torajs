//! The array header offsets and the kernel name lists the element
//! analysis reads: which runtime calls define, extend, write or leave
//! an array's elements. Split from `elem.rs` at the file-size line.
//! A call on no list takes the array out of the analysis — new
//! kernels join a list only once their element effect is read.

/// Array header offsets. Mirrors `torajs_core::ssa_lower`'s
/// `ARR_LEN_OFF` / `ARR_PROPS_OFF` / `ARR_DATA_PTR_OFF` (private to
/// that crate) and, through them, `torajs_arr::layout`.
/// The heap header: refcount word and flags half-word. The two
/// spellings lowering reads them with — `Load(I64, arr, 0)` then
/// `LShr 48`, and `Load(I32, arr, 4)` then a `<< 16` mask — are the
/// [[Extensible]] / [[Writable]] guards on push / pop / shift / fill,
/// and a read of either says nothing about the elements.
pub(super) const ARR_HEADER_WORD_OFF: u64 = 0;
pub(super) const ARR_HEADER_FLAGS_OFF: u64 = 4;
pub(super) const ARR_LEN_OFF: u64 = 8;
pub(super) const ARR_CAP_HEAD_OFF: u64 = 16;
pub(super) const ARR_DATA_PTR_OFF: u64 = 32;

/// Defines a fresh array whose elements are all still unwritten.
pub(super) const ALLOC_CALLS: &[&str] = &["__torajs_arr_alloc", "__torajs_arr_alloc_pooled"];
/// [`ALLOC_CALLS`] for the header passes only. `arr_alloc_any` starts
/// an `any[]` at length 0 with only `FLAG_ARR_ANY` set: no hole,
/// exotic-index or sparse-tail flag, so none of the kernels below finds
/// a getter to run on it. The `new Array(n)` entries start one with
/// `n` slot holes ([`HOLEY_ALLOC_CALLS`]). The interval analyses leave
/// them out: their elements are NaN-boxes the lattice has no range
/// for, and following them would cost a whole escape walk of the body.
const HEADER_ALLOC_CALLS: &[&str] = &[
    "__torajs_arr_alloc_any",
    "__torajs_arr_alloc_any_holes",
    "__torajs_arr_alloc_any_filled_f64",
];
/// The [`HEADER_ALLOC_CALLS`] whose array starts with slot holes: a read
/// of a hole, or a write to one, walks the prototype chain and may run
/// an accessor found there with the array as its receiver, so the
/// array counts as handed to user code from its birth. Each answers
/// null only with a RangeError armed, which the throw check lowering
/// puts right behind the call diverts before any use.
pub(super) const HOLEY_ALLOC_CALLS: &[&str] = &[
    "__torajs_arr_alloc_any_holes",
    "__torajs_arr_alloc_any_filled_f64",
];

/// Whether callee `n` defines a fresh array, for the header passes
/// (`header`) or for the interval analyses.
pub(super) fn allocates(n: &str, header: bool) -> bool {
    ALLOC_CALLS.contains(&n) || header && HEADER_ALLOC_CALLS.contains(&n)
}
/// Returns the same array (possibly reallocated, existing elements
/// carried over) and writes no element.
pub(super) const IDENTITY_CALLS: &[&str] = &["__torajs_arr_reserve"];
/// Returns the same array AND writes argument 1 into an element.
pub(super) const IDENTITY_PUSH_CALLS: &[&str] = &["__torajs_arr_push", "__torajs_arr_push_cold"];
/// Returns the same array AND writes an element no single argument
/// spells: `push_any(arr, tag, value)` stores the NaN-box of the
/// (tag, value) pair, so argument 1 is the tag, not the element.
pub(super) const IDENTITY_PUSH_PAIR_CALLS: &[&str] = &["__torajs_arr_push_any"];
/// Writes argument 1 into an element; returns nothing.
pub(super) const VOID_PUSH_CALLS: &[&str] = &["__torajs_arr_push_unchecked"];
/// Kernels that may leave an element holding a value no write spells:
/// the shift lock raiser moves the elements down and, under a
/// non-writable length, deletes the last index (it reads `undefined`)
/// before it refuses the length write. The `any[]` pair reads rewrite
/// the slot they read: the value read swaps a short-string box for
/// the heap string it stands for (same value, other bits), and the tag
/// read caches a getter's product there on an accessor or hole index
/// (which a tracked array never has, see [`ALLOC_CALLS`]).
pub(super) const HOLE_WRITE_CALLS: &[&str] = &[
    "__torajs_arr_shift_guard",
    "__torajs_arr_get_any_tag",
    "__torajs_arr_get_any_value",
];
/// Admitted kernels that leave the length field as they found it:
/// `reserve` grows capacity only, the species guard reads the props
/// slot, `mark_kind` reads the length to walk the elements, the typed
/// store's refusal and revive read the index flags and the props bag,
/// the `any[]` pair reads read the length to bound the index, and the
/// hole read's test reads only the flags.
/// Every other admitted call is an opaque length def for the length
/// cells, but for [`LEN_GROW_CALLS`].
pub(super) const LEN_INERT_CALLS: &[&str] = &[
    "__torajs_arr_reserve",
    "__torajs_arr_species_guard",
    "__torajs_arr_mark_kind",
    "__torajs_arr_index_check_store",
    "__torajs_arr_index_revive_idx",
    "__torajs_arr_get_any_tag",
    "__torajs_arr_get_any_value",
    "__torajs_arr_hole_is_undefined",
];
/// Admitted kernels that leave the length at or above what they found:
/// the typed store's out-of-bounds arm, called only with an index at
/// or past the length, sets it to that index + 1 or raises.
pub(super) const LEN_GROW_CALLS: &[&str] = &["__torajs_arr_typed_set_grow"];
/// Touches the header or frees the block; no element value effect.
/// The shift kernel moves the head past slot 0 and drops the length
/// (and moves the hole marks a tracked array never carries): the
/// slots still in bounds keep values some write spelled.
/// The tail-delete lock raiser belongs here too: it reads the flags and
/// either does nothing or records a TypeError.
/// The species guard (`Array.prototype.map` and its family, §9.4.2.3)
/// reads the props slot and answers on a null bag; a bag — the only
/// way to a `constructor` getter that could touch the array — is
/// grown by kernels this list already leaves out, so on a tracked
/// array the guard reads and nothing more. Off the list it took the
/// source of every typed `map` out of the analysis, and the map loop
/// re-read the source's data pointer and capacity per step.
/// The `any[]` hole read's test reads the flags and nothing more.
pub(super) const VOID_INERT_CALLS: &[&str] = &[
    "__torajs_arr_species_guard",
    "__torajs_arr_hole_is_undefined",
    "__torajs_arr_mark_kind",
    "__torajs_arr_delete_tail_guard",
    "__torajs_arr_drop",
    "__torajs_arr_drop_scalar",
    "__torajs_arr_drop_any",
    "__torajs_arr_drop_heap",
    "__torajs_arr_drop_str_elems",
    "__torajs_arr_drop_leaf_objs",
    "__torajs_arr_drop_leaf_objs_by_cell",
    "__torajs_arr_shift",
];
