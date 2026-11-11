//! What a function's prologues do to the stack pointer and to the
//! registers its caller expects back, for a target's unwind tables to
//! encode. A prologue covers a range of the function's code, from its
//! first instruction up to the next prologue or the end; outside every
//! range the function's frame is the caller's (a leaf).

/// One prologue instruction an unwinder undoes; registers by their
/// hardware number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// Integer register `.0` pushed.
    Push(u8),
    /// The stack pointer lowered by `.0` bytes.
    Alloc(u32),
    /// All 128 bits of vector register `.0` stored `.1` bytes above the
    /// stack pointer the prologue leaves.
    SaveVector(u8, u32),
}

/// The prologue at the start of `begin..end` of a function's code.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Prologue {
    pub begin: u32,
    pub end: u32,
    /// Bytes from `begin` to the end of the last step's instruction.
    pub len: u32,
    /// Each step, in order, with the offset from `begin` of the
    /// instruction after the one taking it.
    pub steps: Vec<(u32, Step)>,
}
