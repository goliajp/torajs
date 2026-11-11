//! Runtime constants the SSA spells inline.

/// The two runtime statics user code reads INLINE
/// (`GlobalRef` + `Load`) instead of calling an accessor — rotation
/// 470, each such call was a measurable slice of a method-call loop:
/// the in-flight-throw flag `torajs_throw::__torajs_throw_active`
/// (read after every call that may raise; the e-graph's
/// self-tail-call matcher anchors on it) and the live-WeakRef-
/// observer count `torajs_rc::__torajs_weakref_active` (read before
/// a class instance dies).
pub const THROW_ACTIVE_SYM: &str = "___torajs_throw_active";
pub const WEAKREF_ACTIVE_SYM: &str = "___torajs_weakref_active";
/// A tail-position any call (`ssa_lower_tail_call`) stores its
/// arguments in the runtime's argv and calls its resolver through
/// the address, so a module without such a call declares nothing
/// new (`torajs_anyvalue::tail_call`).
pub const TAIL_ARGV_SYM: &str = "___torajs_tail_argv";
pub const TAIL_ENTRY_SYM: &str = "___torajs_any_tail_entry";
pub const TAIL_ENTRY_OWN_SYM: &str = "___torajs_any_tail_entry_own";
/// A tail-position method call's resolver, and the shim that makes the
/// ordinary call when the resolver found nothing to enter.
pub const TAIL_METHOD_SYM: &str = "___torajs_any_tail_method";
pub const TAIL_METHOD_SHIM_SYM: &str = "___torajs_any_tail_method_shim";
/// The immortal `undefined` cells of torajs-rc (an `any` / object
/// slot), torajs-collections (a Str slot) and torajs-str (a Substr
/// slot), compared against by address.
pub(crate) const UNDEF_CELL_SYM: &str = "___TORAJS_UNDEF_CELL";
pub(crate) const STR_UNDEF_CELL_SYM: &str = "___TORAJS_STR_UNDEF_CELL";
pub(crate) const SUBSTR_UNDEF_CELL_SYM: &str = "___TORAJS_SUBSTR_UNDEF_CELL";
/// torajs-str's Latin-1 whitespace table the inline trim scan reads.
pub(crate) const LATIN1_TRIM_WS_SYM: &str = "___TORAJS_LATIN1_TRIM_WS";
/// torajs-rc's builtin prototype slots, one pointer per tag.
pub(crate) const BUILTIN_PROTO_SLOTS_SYM: &str = "___torajs_builtin_proto_slots";
/// torajs-rc's class-touched table, one u32 of bits per class tag
/// (`torajs_abi::dynobj::CLASS_TOUCHED_*`).
pub(crate) const CLASS_TOUCHED_SYM: &str = "___torajs_class_touched";

/// Every runtime definition the SSA names by one of the constants
/// above rather than through a declaration. The SSA spells a runtime
/// name the way Mach-O does, the C name behind one underscore; the
/// link configuration of another format respells exactly these.
pub const RUNTIME_SYMBOLS: [&str; 13] = [
    THROW_ACTIVE_SYM,
    WEAKREF_ACTIVE_SYM,
    TAIL_ARGV_SYM,
    TAIL_ENTRY_SYM,
    TAIL_ENTRY_OWN_SYM,
    TAIL_METHOD_SYM,
    TAIL_METHOD_SHIM_SYM,
    UNDEF_CELL_SYM,
    STR_UNDEF_CELL_SYM,
    SUBSTR_UNDEF_CELL_SYM,
    LATIN1_TRIM_WS_SYM,
    BUILTIN_PROTO_SLOTS_SYM,
    CLASS_TOUCHED_SYM,
];
/// The name prefix of a function's owned copy and its adapter
/// (`ssa_lower_tail_call::own`). The adapter's call of the copy is its tail
/// call, so the copy never inlines into it: the splice would turn the
/// copy's own tail call into a branch to the adapter's return.
pub const TAIL_COPY_PREFIX: &str = "__ptco_";
/// The any-slot tag of a heap cell as `__torajs_anyv_box_from_pair`
/// reads it (torajs-rc `AnySlotTag::Heap`); every other tag boxes an
/// immediate, which no rc kernel touches.
pub const ANY_SLOT_TAG_HEAP: i64 = torajs_abi::AnySlotTag::Heap as i64;
/// Heap-header flag bits (the u16 at +6) that change without a call
/// naming the object: the cycle collector's buffered and color bits.
/// Every other flag moves only inside a runtime call handed the object.
pub const HEADER_FLAGS_COLLECTOR: u16 = torajs_abi::FLAG_BUFFERED | torajs_abi::COLOR_MASK;
/// The header word of a dense `any[]`: `FLAG_ARR_ANY` in the flag
/// half, as the inline element read tests it (`and word, mask` then
/// `icmp eq` against this).
pub const HEADER_WORD_ARR_ANY: i64 = (torajs_abi::FLAG_ARR_ANY as i64) << 48;
/// `FLAG_ARR_ANY_HOLEY` in the header word: an `any[]` cell whose slots
/// may hold the hole word `0`. The inline element read masks it, and the
/// passes that rewrite that read's tests name it through this.
pub const HEADER_WORD_ARR_ANY_HOLEY: i64 = (torajs_abi::FLAG_ARR_ANY_HOLEY as i64) << 48;

/// The quiet NaN an AArch64 FP instruction returns under FPCR.DN,
/// which the program entry selects: every NaN arithmetic produces at
/// run time has exactly these bits, whatever payload its operands
/// carried.
pub const DEFAULT_NAN_BITS: u64 = 0x7FF8_0000_0000_0000;

/// An f64 computed at compile time, as the machine would have
/// produced it. Host f64 arithmetic propagates an operand's NaN
/// payload, and a payload is not inert here: the F64 `undefined`
/// sentinel is a NaN with one, so folding `undefined + 1` on the host
/// would hand back `undefined` where the instruction gives a plain
/// NaN. Every constant fold of an f64 result goes through this.
pub fn fold_f64_result(x: f64) -> f64 {
    if x.is_nan() {
        f64::from_bits(DEFAULT_NAN_BITS)
    } else {
        x
    }
}
