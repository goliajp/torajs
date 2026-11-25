//! Strings: the `Str` cell, the 32-byte `Substr` view, and the two
//! immediates a short literal travels as.
//!
//! ```text
//! Str    0 heap header | 8 length u32 | 12 capacity-or-pool u32 | 16 payload
//! Substr 0 heap header | 8 len u64    | 16 parent ptr           | 24 offset u64
//! ```
//!
//! A `Str` payload is Latin-1 (one byte per code unit) when
//! [`STR_FLAG_IS_LATIN1`] is set, UTF-16LE otherwise.

/// The most code units a Str holds: 2^31 - 1.
///
/// The length field is a u32, and a UTF-16 payload's byte count,
/// twice its length, has to fit one too. JSC's `String::MaxLength` is
/// the same bound, so every string bun builds can be built here (V8
/// stops lower, at 2^29 - 24). ECMA-262 leaves the bound to the
/// implementation (6.1.4); building a longer string raises a
/// RangeError.
pub const STR_MAX_LEN: usize = (1 << 31) - 1;

/// Bytes from the start of a `Str` cell to its first payload byte.
pub const STR_HDR_SIZE: usize = 16;

/// Offset of the `length` u32 (code units). Readers load four bytes.
pub const STR_LEN_OFF: usize = 8;

/// Offset of the u32 capacity slot: the real payload byte count when
/// [`STR_FLAG_HAS_CAPACITY`] is set, otherwise the pool class the
/// block was taken at (zero past the classes or on a static cell).
pub const STR_PAD_OFF: usize = 12;

/// Offset of the first payload byte; always [`STR_HDR_SIZE`].
pub const STR_DATA_OFF: usize = STR_HDR_SIZE;

/// Header flag, bit 1: the payload is Latin-1 rather than UTF-16LE.
pub const STR_FLAG_IS_LATIN1: u16 = 0x0002;

/// Header flag, bit 11: the block owns more payload than its length
/// accounts for, and [`STR_PAD_OFF`] holds the real byte capacity.
/// Bit 11 belongs to other tags elsewhere, disjoint by tag.
pub const STR_FLAG_HAS_CAPACITY: u16 = 1 << 11;

/// Header flag, bit 12: a Latin-1 payload known to be all ASCII. A
/// hint: clear means "not known". Disjoint by tag from the other users
/// of bit 12.
pub const STR_FLAG_IS_ASCII: u16 = 1 << 12;

/// Header flag, bit 7: the text a native raise threw in place of an
/// error instance, `<Name>: <message>`, when no class of that name was
/// injected (the program provably cannot look at the instance). The
/// unhandled-rejection reporter prints such a reason without its
/// `error: ` label, as it prints the instance. Bit 7 is
/// [`crate::flags::FLAG_ERROR`] on an Obj, disjoint by tag.
pub const STR_FLAG_NATIVE_RAISE: u16 = 1 << 7;

/// Payload bytes of a `Str` block taken at the smallest pool class.
pub const STR_POOL_MIN_PAYLOAD: u32 = 16;

/// What [`STR_PAD_OFF`] holds on a block taken at the smallest pool
/// class: such a block holds any payload of at most
/// [`STR_POOL_MIN_PAYLOAD`] bytes and is freed at that size.
pub const STR_POOL_MIN_TAG: u32 = 4;

/// Size of one `Substr` view.
pub const SUBSTR_SIZE: usize = 32;

/// Offset of a view's `len` u64.
pub const SUBSTR_LEN_OFF: usize = 8;

/// Offset of a view's parent pointer.
pub const SUBSTR_PARENT_OFF: usize = 16;

/// Offset of a view's `offset` u64 into its parent.
pub const SUBSTR_OFFSET_OFF: usize = 24;

/// Header flag, bit 0 on a `Tag::Str` view: the view sits inline in a
/// larger allocation (a split block) and owns no storage of its own.
pub const FLAG_SUBSTR_INLINE: u16 = 1 << 0;

/// Header flag, bit 10 on a `Tag::Str` cell: the cell is a `Substr`
/// view, not a `Str`.
pub const FLAG_SUBSTR_VIEW: u16 = 1 << 10;

/// Both substring bits: a `Tag::Str` header with either set is a view
/// ([`FLAG_SUBSTR_INLINE`] or [`FLAG_SUBSTR_VIEW`]) and holds no payload
/// at [`STR_DATA_OFF`].
pub const FLAG_SUBSTR_ANY: u16 = FLAG_SUBSTR_INLINE | FLAG_SUBSTR_VIEW;

/// The header word (refcount 0, `Tag::Str`, flags at bits 48..64) of a
/// view written into a caller's stack record: the split loop's part,
/// a regex replace walk's match. Static, so refcount traffic and drop
/// never touch it, and a view, so every reader goes through its parent.
/// Its storage is the caller's frame, so whatever keeps one past the
/// statement that read it copies it out first.
pub const STACK_VIEW_HEADER: u64 =
    ((crate::flags::FLAG_STATIC_LITERAL | FLAG_SUBSTR_VIEW) as u64) << 48;

/// Bit position of a short literal's code-unit count in its `meta`
/// immediate. The low bits of `meta` carry the header flags the
/// literal's cell would carry ([`STR_FLAG_IS_LATIN1`],
/// [`STR_FLAG_IS_ASCII`]) at their header positions.
pub const LIT_META_LEN_SHIFT: u32 = 4;

/// The code-unit count's bits once shifted down by
/// [`LIT_META_LEN_SHIFT`].
pub const LIT_META_LEN_MASK: u32 = 0xF;

const _: () = assert!(
    (STR_FLAG_IS_LATIN1 | STR_FLAG_IS_ASCII) & ((LIT_META_LEN_MASK as u16) << LIT_META_LEN_SHIFT)
        == 0
);
